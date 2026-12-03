//! USPS Carrier Pickup v3 API (`/pickup/v3/*`).

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::addresses::validate_zip5;
use crate::error::{Result, UspsError};
use crate::serde_helpers::iso_date;
use crate::transport::Transport;

/// Client handle for USPS Carrier Pickup v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct PickupClient<'a> {
    transport: &'a Transport,
}

impl<'a> PickupClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Checks carrier pickup eligibility for an address
    /// (`GET /pickup/v3/carrier-pickup/eligibility`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if address fields are invalid.
    pub async fn check_eligibility(
        &self,
        req: &PickupEligibilityRequest,
    ) -> Result<PickupEligibilityResponse> {
        validate_zip5(&req.zip_code)?;
        let params = [
            ("streetAddress", req.street_address.as_str()),
            ("city", req.city.as_str()),
            ("state", req.state.as_str()),
            ("ZIPCode", req.zip_code.as_str()),
        ];
        self.transport
            .request_json::<PickupEligibilityResponse, ()>(
                Method::GET,
                "/pickup/v3/carrier-pickup/eligibility",
                Some(&params),
                None,
                None,
            )
            .await
    }

    /// Schedules a new carrier pickup (`POST /pickup/v3/carrier-pickup`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::Api`] or [`UspsError::Http`] on failure.
    pub async fn schedule(&self, req: &SchedulePickupRequest) -> Result<PickupConfirmation> {
        self.transport
            .request_json(
                Method::POST,
                "/pickup/v3/carrier-pickup",
                None,
                Some(req),
                None,
            )
            .await
    }

    /// Updates an existing scheduled carrier pickup
    /// (`PUT /pickup/v3/carrier-pickup/{confirmationNumber}`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `confirmation_number` is empty.
    pub async fn update(
        &self,
        confirmation_number: &str,
        req: &SchedulePickupRequest,
    ) -> Result<PickupConfirmation> {
        validate_confirmation_number(confirmation_number)?;
        let path = format!("/pickup/v3/carrier-pickup/{confirmation_number}");
        self.transport
            .request_json(Method::PUT, &path, None, Some(req), None)
            .await
    }

    /// Cancels a scheduled carrier pickup
    /// (`DELETE /pickup/v3/carrier-pickup/{confirmationNumber}`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `confirmation_number` is empty.
    pub async fn cancel(&self, confirmation_number: &str) -> Result<PickupCancelResponse> {
        validate_confirmation_number(confirmation_number)?;
        let path = format!("/pickup/v3/carrier-pickup/{confirmation_number}");
        self.transport
            .request_json::<PickupCancelResponse, ()>(Method::DELETE, &path, None, None, None)
            .await
    }
}

/// Query parameters for `GET /pickup/v3/carrier-pickup/eligibility`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickupEligibilityRequest {
    /// Street address.
    pub street_address: String,
    /// City name.
    pub city: String,
    /// Two-letter state code.
    pub state: String,
    /// Five-digit ZIP Code.
    pub zip_code: String,
}

/// Response from `GET /pickup/v3/carrier-pickup/eligibility`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickupEligibilityResponse {
    /// Whether carrier pickup is available at the address.
    pub eligible: Option<bool>,
    /// Earliest available pickup date (`YYYY-MM-DD`).
    pub first_available_date: Option<String>,
}

/// Pickup address and contact info for scheduling/updating a carrier pickup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickupAddress {
    /// Contact first name.
    pub first_name: String,
    /// Contact last name.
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
}

/// Package count by service type for carrier pickup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickupPackageCount {
    /// Service type (e.g., `PRIORITY_MAIL`, `GROUND_ADVANTAGE`).
    pub package_type: String,
    /// Number of packages of this type.
    pub count: u32,
}

/// Request payload for `POST` / `PUT` `/pickup/v3/carrier-pickup`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulePickupRequest {
    /// Requested pickup date (`YYYY-MM-DD`).
    #[serde(with = "iso_date")]
    pub pickup_date: Date,
    /// Pickup address and contact.
    pub pickup_address: PickupAddress,
    /// Package counts by mail class.
    pub packages: Vec<PickupPackageCount>,
    /// Total estimated weight in pounds.
    pub estimated_weight: f64,
    /// Package location (e.g., `FRONT_DOOR`, `BACK_DOOR`, `MAILBOX`).
    pub package_location: String,
    /// Optional special instructions for the carrier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub special_instructions: Option<String>,
}

/// Confirmation returned when scheduling or updating a pickup.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickupConfirmation {
    /// USPS pickup confirmation number.
    pub confirmation_number: String,
    /// Scheduled pickup date.
    pub pickup_date: Option<String>,
}

/// Response returned when canceling a pickup.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickupCancelResponse {
    /// Confirmation number that was canceled.
    pub confirmation_number: Option<String>,
    /// Cancellation status.
    pub status: Option<String>,
}

fn validate_confirmation_number(num: &str) -> Result<()> {
    if num.trim().is_empty() {
        return Err(UspsError::InvalidConfig(
            "confirmation_number must not be empty".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use time::Month;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    async fn mock_client(server: &MockServer) -> UspsClient {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_pck",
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
    async fn pickup_schedule_and_cancel_should_succeed() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("POST"))
            .and(path("/pickup/v3/carrier-pickup"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "confirmationNumber": "WTC123456",
                "pickupDate": "2026-06-08"
            })))
            .mount(&server)
            .await;

        Mock::given(method("DELETE"))
            .and(path("/pickup/v3/carrier-pickup/WTC123456"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "confirmationNumber": "WTC123456",
                "status": "CANCELED"
            })))
            .mount(&server)
            .await;

        let req = SchedulePickupRequest {
            pickup_date: Date::from_calendar_date(2026, Month::June, 8).unwrap(),
            pickup_address: PickupAddress {
                first_name: "Jane".to_owned(),
                last_name: "Doe".to_owned(),
                firm: None,
                street_address: "123 Main St".to_owned(),
                secondary_address: None,
                city: "Austin".to_owned(),
                state: "TX".to_owned(),
                zip_code: "78701".to_owned(),
            },
            packages: vec![PickupPackageCount {
                package_type: "PRIORITY_MAIL".to_owned(),
                count: 2,
            }],
            estimated_weight: 5.0,
            package_location: "FRONT_DOOR".to_owned(),
            special_instructions: None,
        };

        let conf = client.pickup().schedule(&req).await.unwrap();
        assert_eq!(conf.confirmation_number, "WTC123456");

        let canceled = client
            .pickup()
            .cancel(&conf.confirmation_number)
            .await
            .unwrap();
        assert_eq!(canceled.status.as_deref(), Some("CANCELED"));
    }
}
