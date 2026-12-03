//! HTTP transport layer with `OAuth2` injection, `401` refresh, `429` handling,
//! and idempotency-aware exponential backoff with jitter.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{CONTENT_TYPE, HeaderMap, RETRY_AFTER};
use reqwest::{Method, StatusCode};
use secrecy::ExposeSecret;
use serde::Serialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::auth::TokenProvider;
use crate::config::RetryConfig;
use crate::error::{Result, UspsError, parse_api_error};

/// Shared HTTP transport used by all API modules.
#[derive(Debug, Clone)]
pub(crate) struct Transport {
    http: reqwest::Client,
    base_url: Url,
    auth: Arc<TokenProvider>,
    retry: RetryConfig,
}

impl Transport {
    pub(crate) fn new(
        http: reqwest::Client,
        base_url: Url,
        auth: Arc<TokenProvider>,
        retry: RetryConfig,
    ) -> Self {
        Self {
            http,
            base_url,
            auth,
            retry,
        }
    }

    pub(crate) fn base_url(&self) -> &Url {
        &self.base_url
    }

    pub(crate) async fn verify_auth(&self) -> Result<()> {
        let _ = self.auth.access_token().await?;
        Ok(())
    }

    /// Executes an authenticated request and deserializes a JSON response.
    pub(crate) async fn request_json<T, B>(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(&str, &str)]>,
        body: Option<&B>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<T>
    where
        T: DeserializeOwned,
        B: Serialize + ?Sized,
    {
        let bytes = self
            .execute_bytes(method, path, query, body, extra_headers)
            .await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Executes an authenticated request and returns raw response bytes.
    pub(crate) async fn execute_bytes<B>(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(&str, &str)]>,
        body: Option<&B>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<Vec<u8>>
    where
        B: Serialize + ?Sized,
    {
        let (_, bytes) = self
            .execute_with_content_type(method, path, query, body, extra_headers)
            .await?;
        Ok(bytes)
    }

    /// Executes an authenticated request and returns `(Content-Type, raw bytes)`.
    pub(crate) async fn execute_with_content_type<B>(
        &self,
        method: Method,
        path: &str,
        query: Option<&[(&str, &str)]>,
        body: Option<&B>,
        extra_headers: Option<&HeaderMap>,
    ) -> Result<(Option<String>, Vec<u8>)>
    where
        B: Serialize + ?Sized,
    {
        let url = self.base_url.join(path.trim_start_matches('/'))?;
        let idempotent = is_idempotent(&method);
        let mut auth_refreshed = false;
        let mut attempt: u32 = 0;

        loop {
            let token = self.auth.access_token().await?;
            let mut builder = self
                .http
                .request(method.clone(), url.clone())
                .bearer_auth(token.expose_secret());

            if let Some(q) = query {
                builder = builder.query(q);
            }
            if let Some(headers) = extra_headers {
                builder = builder.headers(headers.clone());
            }
            if let Some(payload) = body {
                builder = builder.json(payload);
            }

            let response = match builder.send().await {
                Ok(resp) => resp,
                Err(err) => {
                    if idempotent
                        && attempt < self.retry.max_retries
                        && is_retryable_transport(&err)
                    {
                        self.sleep_backoff(attempt, None).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(UspsError::Http(err));
                }
            };

            let status = response.status();
            let retry_after = parse_retry_after(response.headers());
            let content_type = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);

            if status.is_success() {
                return Ok((content_type, response.bytes().await?.to_vec()));
            }

            // Refresh expired/revoked token once on 401 before failing.
            if status == StatusCode::UNAUTHORIZED && !auth_refreshed {
                auth_refreshed = true;
                self.auth.invalidate().await;
                continue;
            }

            let can_retry = (status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS)
                && idempotent
                && attempt < self.retry.max_retries;

            if can_retry {
                self.sleep_backoff(attempt, retry_after).await;
                attempt += 1;
                continue;
            }

            let text = response.text().await.unwrap_or_default();
            return Err(parse_api_error(status, &text, retry_after));
        }
    }

    async fn sleep_backoff(&self, attempt: u32, retry_after: Option<Duration>) {
        let base_delay = retry_after.unwrap_or_else(|| {
            let factor = 2_u32.saturating_pow(attempt);
            self.retry.initial_backoff.saturating_mul(factor)
        });
        let capped = base_delay.min(self.retry.max_backoff);
        let jittered = apply_jitter(capped, attempt);
        tokio::time::sleep(jittered).await;
    }
}

const fn is_idempotent(method: &Method) -> bool {
    matches!(
        *method,
        Method::GET | Method::PUT | Method::DELETE | Method::HEAD | Method::OPTIONS
    )
}

fn is_retryable_transport(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect()
}

fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    let raw = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();
    raw.parse::<u64>().ok().map(Duration::from_secs)
}

/// Applies up to +25% deterministic-ish jitter without pulling a random crate.
fn apply_jitter(duration: Duration, attempt: u32) -> Duration {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::from(d.subsec_nanos()));
    let mix = nanos ^ (u64::from(attempt).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let pct = mix % 26; // 0..=25%
    let extra = duration.as_millis().saturating_mul(u128::from(pct)) / 100;
    let extra_ms = u64::try_from(extra).unwrap_or(u64::MAX);
    duration.saturating_add(Duration::from_millis(extra_ms))
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::auth::Credentials;
    use secrecy::SecretString;

    async fn test_transport(server: &MockServer, max_retries: u32) -> Transport {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_test",
                "expires_in": 3600
            })))
            .mount(server)
            .await;

        let base = Url::parse(&server.uri()).unwrap();
        let http = reqwest::Client::new();
        let auth = Arc::new(
            TokenProvider::new(
                http.clone(),
                &base,
                Credentials {
                    client_id: "id".to_owned(),
                    client_secret: SecretString::from("sec"),
                },
            )
            .unwrap(),
        );
        Transport::new(
            http,
            base,
            auth,
            RetryConfig {
                max_retries,
                initial_backoff: Duration::from_millis(5),
                max_backoff: Duration::from_millis(20),
            },
        )
    }

    #[tokio::test]
    async fn transport_should_retry_idempotent_get_on_503() {
        let server = MockServer::start().await;
        let transport = test_transport(&server, 2).await;

        Mock::given(method("GET"))
            .and(path("/test"))
            .and(header("authorization", "Bearer tok_test"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(1)
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/test"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
            .mount(&server)
            .await;

        let res: serde_json::Value = transport
            .request_json::<_, ()>(Method::GET, "/test", None, None, None)
            .await
            .unwrap();
        assert_eq!(res["ok"], true);
    }

    #[tokio::test]
    async fn transport_should_not_retry_non_idempotent_post_on_503() {
        let server = MockServer::start().await;
        let transport = test_transport(&server, 2).await;

        Mock::given(method("POST"))
            .and(path("/labels"))
            .respond_with(ResponseTemplate::new(503).set_body_string("unavailable"))
            .expect(1)
            .mount(&server)
            .await;

        let err = transport
            .request_json::<serde_json::Value, _>(
                Method::POST,
                "/labels",
                None,
                Some(&serde_json::json!({"a": 1})),
                None,
            )
            .await
            .unwrap_err();

        match err {
            UspsError::Api(api) => assert_eq!(api.status, 503),
            other => panic!("expected Api(503), got {other:?}"),
        }
    }
}
