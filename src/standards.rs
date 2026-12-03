//! USPS Service Standards Directory (`/service-standards-directory/v3/*`),
//! International Service Standards (`/international-service-standards/v3/*`),
//! and Service Standards Files (`/service-standards-files/v3/*`) APIs.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::addresses::validate_zip5;
use crate::error::{Result, UspsError};
use crate::serde_helpers::opt_iso_date;
use crate::transport::Transport;

/// Client handle for USPS Service Standards v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct StandardsClient<'a> {
    transport: &'a Transport,
}

impl<'a> StandardsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Retrieves valid 5-digit ZIP codes mapped in the Service Standards Directory
    /// (`GET /service-standards-directory/v3/zip5Codes`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Api`] or [`UspsError::Http`] on failure.
    pub async fn zip5_codes(&self) -> Result<Vec<String>> {
        self.transport
            .request_json::<Vec<String>, ()>(
                Method::GET,
                "/service-standards-directory/v3/zip5Codes",
                None,
                None,
                None,
            )
            .await
    }

    /// Queries domestic service standard benchmarks
    /// (`POST /service-standards-directory/v3/reporter`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if origin/destination ZIPs are invalid.
    pub async fn domestic_estimates(
        &self,
        req: &ServiceStandardsRequest,
    ) -> Result<Vec<ServiceStandardEstimate>> {
        validate_zip5(&req.origin_zip_code)?;
        validate_zip5(&req.destination_zip_code)?;
        self.transport
            .request_json(
                Method::POST,
                "/service-standards-directory/v3/reporter",
                None,
                Some(req),
                None,
            )
            .await
    }

    /// Queries international service standard estimates
    /// (`GET /international-service-standards/v3/estimates`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `origin_zip_code` or
    /// `destination_country_code` is invalid.
    pub async fn international_estimates(
        &self,
        req: &InternationalStandardsQuery,
    ) -> Result<Vec<ServiceStandardEstimate>> {
        req.validate()?;
        let mut params: Vec<(&str, &str)> = vec![
            ("originZIPCode", req.origin_zip_code.as_str()),
            (
                "destinationCountryCode",
                req.destination_country_code.as_str(),
            ),
        ];
        if let Some(mc) = &req.mail_class {
            params.push(("mailClass", mc.as_str()));
        }
        self.transport
            .request_json::<Vec<ServiceStandardEstimate>, ()>(
                Method::GET,
                "/international-service-standards/v3/estimates",
                Some(&params),
                None,
                None,
            )
            .await
    }

    /// Lists available Service Standards bulk data files
    /// (`GET /service-standards-files/v3/files`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Api`] or [`UspsError::Http`] on failure.
    pub async fn list_files(&self) -> Result<Vec<ServiceStandardFile>> {
        self.transport
            .request_json::<Vec<ServiceStandardFile>, ()>(
                Method::GET,
                "/service-standards-files/v3/files",
                None,
                None,
                None,
            )
            .await
    }

    /// Generates a time-limited signed download URL for a service standards file
    /// (`GET /service-standards-files/v3/files/{fileID}/generate-signed-url`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `file_id` is empty.
    pub async fn generate_signed_url(&self, file_id: &str) -> Result<SignedUrlResponse> {
        if file_id.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "file_id must not be empty".to_owned(),
            ));
        }
        let path = format!("/service-standards-files/v3/files/{file_id}/generate-signed-url");
        self.transport
            .request_json::<SignedUrlResponse, ()>(Method::GET, &path, None, None, None)
            .await
    }
}

/// Request payload for `POST /service-standards-directory/v3/reporter`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStandardsRequest {
    /// Five-digit origin ZIP Code.
    #[serde(rename = "originZIPCode")]
    pub origin_zip_code: String,
    /// Five-digit destination ZIP Code.
    #[serde(rename = "destinationZIPCode")]
    pub destination_zip_code: String,
    /// Optional mail class filter (e.g., `PRIORITY_MAIL`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_class: Option<String>,
    /// Optional acceptance/mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub acceptance_date: Option<Date>,
}

/// Query parameters for `GET /international-service-standards/v3/estimates`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternationalStandardsQuery {
    /// Five-digit US origin ZIP Code.
    pub origin_zip_code: String,
    /// Two-letter ISO 3166-1 alpha-2 destination country code.
    pub destination_country_code: String,
    /// Optional international mail class.
    pub mail_class: Option<String>,
}

impl InternationalStandardsQuery {
    fn validate(&self) -> Result<()> {
        validate_zip5(&self.origin_zip_code)?;
        if self.destination_country_code.len() != 2
            || !self
                .destination_country_code
                .bytes()
                .all(|b| b.is_ascii_alphabetic())
        {
            return Err(UspsError::InvalidConfig(format!(
                "destination_country_code must be a 2-letter ISO code, got '{}'",
                self.destination_country_code
            )));
        }
        Ok(())
    }
}

/// Service standard delivery benchmark estimate.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStandardEstimate {
    /// Mail class identifier.
    pub mail_class: Option<String>,
    /// Service standard message (e.g., `"2 Days"`).
    pub service_standard_message: Option<String>,
    /// Number of transit days.
    pub service_standard: Option<String>,
    /// Scheduled delivery date (`YYYY-MM-DD`), if provided.
    pub delivery_date: Option<String>,
}

/// Metadata for a downloadable Service Standards bulk file.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStandardFile {
    /// Unique file identifier.
    #[serde(rename = "fileID")]
    pub file_id: String,
    /// File name or title.
    pub file_name: Option<String>,
    /// File category or description.
    pub description: Option<String>,
}

/// Response from `GET /service-standards-files/v3/files/{fileID}/generate-signed-url`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedUrlResponse {
    /// Pre-signed download URL.
    pub signed_url: String,
    /// Optional expiration timestamp.
    pub expires_at: Option<String>,
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    async fn mock_client(server: &MockServer) -> UspsClient {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_std",
                "expires_in": 3600
            })))
            .mount(server)
            .await;

        UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap()
    }

    #[tokio::test]
    async fn domestic_estimates_should_parse_benchmarks() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("POST"))
            .and(path("/service-standards-directory/v3/reporter"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                {
                    "mailClass": "PRIORITY_MAIL",
                    "serviceStandard": "2",
                    "serviceStandardMessage": "2 Days",
                    "deliveryDate": "2026-06-08"
                }
            ])))
            .mount(&server)
            .await;

        let res = client
            .standards()
            .domestic_estimates(&ServiceStandardsRequest {
                origin_zip_code: "10001".to_owned(),
                destination_zip_code: "90210".to_owned(),
                mail_class: Some("PRIORITY_MAIL".to_owned()),
                acceptance_date: None,
            })
            .await
            .unwrap();

        assert_eq!(res.len(), 1);
        assert_eq!(res[0].service_standard_message.as_deref(), Some("2 Days"));
    }

    #[tokio::test]
    async fn generate_signed_url_should_reject_empty_file_id() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let err = client
            .standards()
            .generate_signed_url("  ")
            .await
            .unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }
}
