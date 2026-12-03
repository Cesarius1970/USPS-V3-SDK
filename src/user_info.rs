//! USPS `UserInfo` 3.0 OIDC API (`/oauth2-oidc/v3/userinfo`).

use reqwest::Method;
use serde::Deserialize;
use serde_json::Value;

use crate::error::Result;
use crate::transport::Transport;

/// Client handle for USPS `UserInfo` 3.0 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct UserInfoClient<'a> {
    transport: &'a Transport,
}

impl<'a> UserInfoClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Retrieves granted OIDC claims (`CRID`s, `MID`s, payment accounts, permits)
    /// for the authenticated application (`GET /oauth2-oidc/v3/userinfo`).
    ///
    /// # Errors
    ///
    /// Returns [`crate::UspsError::Api`] or [`crate::UspsError::Http`] on failure.
    pub async fn get(&self) -> Result<UserInfoResponse> {
        self.transport
            .request_json::<UserInfoResponse, ()>(
                Method::GET,
                "/oauth2-oidc/v3/userinfo",
                None,
                None,
                None,
            )
            .await
    }
}

/// OIDC claims returned by `GET /oauth2-oidc/v3/userinfo`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UserInfoResponse {
    /// Subject identifier.
    pub sub: Option<String>,
    /// Granted Customer Registration IDs (`CRID`s).
    #[serde(default)]
    pub crids: Vec<String>,
    /// Granted Mailer IDs (`MID`s).
    #[serde(default)]
    pub mids: Vec<String>,
    /// Additional USPS scope-specific claims preserved verbatim.
    #[serde(flatten)]
    pub extra_claims: Value,
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::UspsClient;

    #[tokio::test]
    async fn userinfo_get_should_parse_crids_and_extra_claims() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_ui",
                "expires_in": 3600
            })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/oauth2-oidc/v3/userinfo"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sub": "app-123",
                "crids": ["11223344"],
                "mids": ["900112233"],
                "email": "dev@example.com"
            })))
            .mount(&server)
            .await;

        let client = UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap();

        let info = client.user_info().get().await.unwrap();
        assert_eq!(info.sub.as_deref(), Some("app-123"));
        assert_eq!(info.crids, vec!["11223344"]);
        assert_eq!(info.extra_claims["email"], "dev@example.com");
    }
}
