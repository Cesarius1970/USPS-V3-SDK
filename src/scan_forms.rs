//! USPS SCAN Forms v3 API (`/scan-forms/v3/*`).

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::addresses::validate_zip5;
use crate::error::{Result, UspsError};
use crate::serde_helpers::iso_date;
use crate::transport::Transport;

/// Client handle for USPS SCAN Forms v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct ScanFormsClient<'a> {
    transport: &'a Transport,
}

impl<'a> ScanFormsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Generates a PS Form 5630 SCAN manifest (`POST /scan-forms/v3/scan-form`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `entry_facility_zip_code` is invalid
    /// or `tracking_numbers` is empty.
    pub async fn create(&self, req: &ScanFormRequest) -> Result<ScanFormResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/scan-forms/v3/scan-form",
                None,
                Some(req),
                None,
            )
            .await
    }
}

/// Sender address printed on the SCAN form header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFormAddress {
    /// Sender first name.
    pub first_name: String,
    /// Sender last name.
    pub last_name: String,
    /// Optional firm/business name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firm: Option<String>,
    /// Street address.
    pub street_address: String,
    /// Optional secondary unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary_address: Option<String>,
    /// City name.
    pub city: String,
    /// Two-letter state code.
    pub state: String,
    /// Five-digit ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: String,
    /// Optional 4-digit ZIP+4.
    #[serde(rename = "ZIPPlus4", skip_serializing_if = "Option::is_none")]
    pub zip_plus_4: Option<String>,
}

/// Shipment tracking numbers consolidated onto the SCAN form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFormShipment {
    /// Tracking numbers included in the manifest.
    pub tracking_numbers: Vec<String>,
}

/// Request payload for `POST /scan-forms/v3/scan-form`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFormRequest {
    /// Form identifier (typically `"5630"`).
    pub form: String,
    /// Output image format (`"PDF"` or `"TIFF"`).
    pub image_type: String,
    /// Label layout (e.g., `"8.5x11LABEL"`).
    pub label_type: String,
    /// Mailing date (`YYYY-MM-DD`).
    #[serde(with = "iso_date")]
    pub mailing_date: Date,
    /// Entry facility 5-digit ZIP Code.
    #[serde(rename = "entryFacilityZIPCode")]
    pub entry_facility_zip_code: String,
    /// Destination entry facility type (e.g., `"NONE"`).
    pub destination_entry_facility_type: String,
    /// Whether to overwrite mailing date on included labels.
    pub overwrite_mailing_date: bool,
    /// Consolidated shipment tracking numbers.
    pub shipment: ScanFormShipment,
    /// Origin sender address.
    pub from_address: ScanFormAddress,
}

impl ScanFormRequest {
    fn validate(&self) -> Result<()> {
        validate_zip5(&self.entry_facility_zip_code)?;
        if self.shipment.tracking_numbers.is_empty() {
            return Err(UspsError::InvalidConfig(
                "shipment.tracking_numbers must not be empty".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Response from `POST /scan-forms/v3/scan-form`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFormResponse {
    /// Manifest metadata (including master barcode / form ID).
    pub scan_form_metadata: Option<ScanFormMetadata>,
    /// Base64-encoded manifest image (`PDF` or `TIFF`), when returned in JSON.
    pub scan_form_image: Option<String>,
}

/// Metadata for a generated SCAN form.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFormMetadata {
    /// Master tracking / manifest barcode number.
    #[serde(rename = "SCANFormNumber")]
    pub scan_form_number: Option<String>,
}

#[cfg(test)]
mod tests {
    use time::Month;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    #[tokio::test]
    async fn scan_form_create_should_parse_metadata() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_sf",
                "expires_in": 3600
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/scan-forms/v3/scan-form"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "scanFormMetadata": {
                    "SCANFormNumber": "9275090119356200000001"
                },
                "scanFormImage": "JVBERi0xLjQK"
            })))
            .mount(&server)
            .await;

        let client = UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap();

        let req = ScanFormRequest {
            form: "5630".to_owned(),
            image_type: "PDF".to_owned(),
            label_type: "8.5x11LABEL".to_owned(),
            mailing_date: Date::from_calendar_date(2026, Month::June, 6).unwrap(),
            entry_facility_zip_code: "45011".to_owned(),
            destination_entry_facility_type: "NONE".to_owned(),
            overwrite_mailing_date: false,
            shipment: ScanFormShipment {
                tracking_numbers: vec!["9400111899223344556677".to_owned()],
            },
            from_address: ScanFormAddress {
                first_name: "Leroy".to_owned(),
                last_name: "Brown".to_owned(),
                firm: None,
                street_address: "4261 Port Union Road".to_owned(),
                secondary_address: None,
                city: "West Chester".to_owned(),
                state: "OH".to_owned(),
                zip_code: "45011".to_owned(),
                zip_plus_4: None,
            },
        };

        let res = client.scan_forms().create(&req).await.unwrap();
        assert_eq!(
            res.scan_form_metadata.unwrap().scan_form_number.as_deref(),
            Some("9275090119356200000001")
        );
    }
}
