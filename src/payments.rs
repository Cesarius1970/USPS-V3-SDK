//! USPS Payments v3 API (`/payments/v3/*`).

use std::fmt;

use reqwest::Method;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::error::{Result, UspsError};
use crate::transport::Transport;

/// Client handle for USPS Payments v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct PaymentsClient<'a> {
    transport: &'a Transport,
}

impl<'a> PaymentsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Requests an `X-Payment-Authorization-Token` for label purchases
    /// (`POST /payments/v3/payment-authorization`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `roles` is empty, or API/HTTP errors.
    pub async fn authorize(
        &self,
        req: &PaymentAuthorizationRequest,
    ) -> Result<PaymentAuthorizationResponse> {
        if req.roles.is_empty() {
            return Err(UspsError::InvalidConfig(
                "at least one payment role is required".to_owned(),
            ));
        }
        let raw: RawPaymentAuthResponse = self
            .transport
            .request_json(
                Method::POST,
                "/payments/v3/payment-authorization",
                None,
                Some(req),
                None,
            )
            .await?;

        Ok(PaymentAuthorizationResponse {
            payment_authorization_token: SecretString::from(raw.payment_authorization_token),
        })
    }
}

/// Payment role entry for `POST /payments/v3/payment-authorization`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRole {
    /// Operational role name (e.g., `"PAYER"`, `"LABEL_OWNER"`).
    pub role_name: String,
    /// Customer Registration ID (`CRID`).
    #[serde(rename = "CRID")]
    pub crid: String,
    /// Mailer ID (`MID`).
    #[serde(rename = "MID")]
    pub mid: String,
    /// Optional Manifest Mailer ID.
    #[serde(rename = "manifestMID", skip_serializing_if = "Option::is_none")]
    pub manifest_mid: Option<String>,
    /// Account type (`"EPS"` or `"PERMIT"`).
    pub account_type: String,
    /// EPS or Permit account number.
    pub account_number: String,
    /// Permit Post Office ZIP Code (required for `"PERMIT"` accounts).
    #[serde(rename = "permitZIPCode", skip_serializing_if = "Option::is_none")]
    pub permit_zip_code: Option<String>,
}

/// Request payload for `POST /payments/v3/payment-authorization`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaymentAuthorizationRequest {
    /// Account roles authorizing the transaction.
    pub roles: Vec<PaymentRole>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPaymentAuthResponse {
    payment_authorization_token: String,
}

/// Response from `POST /payments/v3/payment-authorization`.
///
/// The token is stored in [`SecretString`] and redacted in `Debug` output.
#[derive(Clone)]
pub struct PaymentAuthorizationResponse {
    /// Token passed in the `X-Payment-Authorization-Token` header for label APIs.
    pub payment_authorization_token: SecretString,
}

impl fmt::Debug for PaymentAuthorizationResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaymentAuthorizationResponse")
            .field("payment_authorization_token", &"[REDACTED]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    #[tokio::test]
    async fn payment_authorization_should_redact_token_in_debug() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_pay",
                "expires_in": 3600
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/payments/v3/payment-authorization"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "paymentAuthorizationToken": "pay_secret_999"
            })))
            .mount(&server)
            .await;

        let client = UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap();

        let res = client
            .payments()
            .authorize(&PaymentAuthorizationRequest {
                roles: vec![PaymentRole {
                    role_name: "PAYER".to_owned(),
                    crid: "123456".to_owned(),
                    mid: "900000".to_owned(),
                    manifest_mid: None,
                    account_type: "EPS".to_owned(),
                    account_number: "10000001".to_owned(),
                    permit_zip_code: None,
                }],
            })
            .await
            .unwrap();

        assert_eq!(
            res.payment_authorization_token.expose_secret(),
            "pay_secret_999"
        );
        let debug_str = format!("{res:?}");
        assert!(!debug_str.contains("pay_secret_999"));
        assert!(debug_str.contains("[REDACTED]"));
    }
}
