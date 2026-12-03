//! Thread-safe OAuth 2.0 `client_credentials` token provider.

use std::fmt;
use std::time::{Duration, Instant};

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, RwLock};
use url::Url;

use crate::error::{Result, UspsError, parse_oauth_error};

/// Refresh tokens 60 seconds before nominal expiry to avoid edge-of-window 401s.
const EXPIRY_SKEW: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub(crate) struct Credentials {
    pub client_id: String,
    pub client_secret: SecretString,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("client_id", &self.client_id)
            .field("client_secret", &"[REDACTED]")
            .finish()
    }
}

struct CachedToken {
    access_token: SecretString,
    expires_at: Instant,
}

impl CachedToken {
    fn is_valid(&self) -> bool {
        Instant::now() + EXPIRY_SKEW < self.expires_at
    }
}

#[derive(Serialize)]
struct TokenRequest<'a> {
    client_id: &'a str,
    client_secret: &'a str,
    grant_type: &'static str,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default = "default_expires_in")]
    expires_in: u64,
}

const fn default_expires_in() -> u64 {
    3600
}

/// Manages OAuth 2.0 bearer token acquisition, caching, and thread-safe refresh.
pub(crate) struct TokenProvider {
    http: reqwest::Client,
    token_url: Url,
    credentials: Credentials,
    cache: RwLock<Option<CachedToken>>,
    refresh_lock: Mutex<()>,
}

impl fmt::Debug for TokenProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenProvider")
            .field("token_url", &self.token_url.as_str())
            .field("credentials", &self.credentials)
            .finish_non_exhaustive()
    }
}

impl TokenProvider {
    pub(crate) fn new(
        http: reqwest::Client,
        base_url: &Url,
        credentials: Credentials,
    ) -> Result<Self> {
        let token_url = base_url.join("oauth2/v3/token")?;
        Ok(Self {
            http,
            token_url,
            credentials,
            cache: RwLock::new(None),
            refresh_lock: Mutex::new(()),
        })
    }

    /// Returns a valid bearer token, fetching or refreshing it if needed.
    pub(crate) async fn access_token(&self) -> Result<SecretString> {
        {
            let guard = self.cache.read().await;
            if let Some(cached) = guard.as_ref()
                && cached.is_valid()
            {
                return Ok(cached.access_token.clone());
            }
        }

        // Single-flight lock: prevents concurrent callers from issuing duplicate token requests.
        let _refresh_guard = self.refresh_lock.lock().await;
        {
            let guard = self.cache.read().await;
            if let Some(cached) = guard.as_ref()
                && cached.is_valid()
            {
                return Ok(cached.access_token.clone());
            }
        }

        let fresh = self.fetch_token().await?;
        let token = fresh.access_token.clone();
        *self.cache.write().await = Some(fresh);
        Ok(token)
    }

    /// Clears the cached token so the next request forces a fresh `OAuth2` exchange.
    pub(crate) async fn invalidate(&self) {
        *self.cache.write().await = None;
    }

    async fn fetch_token(&self) -> Result<CachedToken> {
        let payload = TokenRequest {
            client_id: &self.credentials.client_id,
            client_secret: self.credentials.client_secret.expose_secret(),
            grant_type: "client_credentials",
        };

        let response = self
            .http
            .post(self.token_url.clone())
            .json(&payload)
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(parse_oauth_error(status, &body));
        }

        let parsed: TokenResponse = serde_json::from_str(&body).map_err(|err| {
            UspsError::InvalidResponse(format!("invalid OAuth2 token payload: {err}"))
        })?;

        let ttl = Duration::from_secs(parsed.expires_in);
        Ok(CachedToken {
            access_token: SecretString::from(parsed.access_token),
            expires_at: Instant::now() + ttl,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    #[tokio::test]
    async fn token_provider_should_cache_and_reuse_token() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_123",
                "token_type": "Bearer",
                "expires_in": 3600
            })))
            .expect(1)
            .mount(&server)
            .await;

        let provider = Arc::new(
            TokenProvider::new(
                reqwest::Client::new(),
                &Url::parse(&server.uri()).unwrap(),
                Credentials {
                    client_id: "id".to_owned(),
                    client_secret: SecretString::from("secret"),
                },
            )
            .unwrap(),
        );

        let (t1, t2) = tokio::join!(provider.access_token(), provider.access_token());
        assert_eq!(t1.unwrap().expose_secret(), "tok_123");
        assert_eq!(t2.unwrap().expose_secret(), "tok_123");
    }

    #[tokio::test]
    async fn token_provider_should_refresh_after_invalidate() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_fresh",
                "expires_in": 3600
            })))
            .expect(2)
            .mount(&server)
            .await;

        let provider = TokenProvider::new(
            reqwest::Client::new(),
            &Url::parse(&server.uri()).unwrap(),
            Credentials {
                client_id: "id".to_owned(),
                client_secret: SecretString::from("secret"),
            },
        )
        .unwrap();

        let _ = provider.access_token().await.unwrap();
        provider.invalidate().await;
        let t2 = provider.access_token().await.unwrap();
        assert_eq!(t2.expose_secret(), "tok_fresh");
    }
}
