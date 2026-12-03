//! USPS Tracking v3 API (`/tracking/v3/*`).

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;
use time::format_description::well_known::Iso8601;

use crate::error::{Result, UspsError};
use crate::serde_helpers::opt_iso_date;
use crate::transport::Transport;

/// Client handle for USPS Tracking v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct TrackingClient<'a> {
    transport: &'a Transport,
}

impl<'a> TrackingClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Retrieves tracking status and events for a tracking number
    /// (`GET /tracking/v3/tracking/{trackingNumber}`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `tracking_number` is empty or
    /// `mailing_date` cannot be formatted, or API/HTTP errors.
    pub async fn get(&self, req: &TrackingQuery) -> Result<TrackingResponse> {
        validate_tracking_number(&req.tracking_number)?;
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(expand) = req.expand {
            params.push(("expand", expand.as_str().to_owned()));
        }
        if let Some(zip) = &req.destination_zip_code {
            params.push(("destinationZIPCode", zip.clone()));
        }
        if let Some(date) = req.mailing_date {
            let formatted = date
                .format(&Iso8601::DATE)
                .map_err(|err| UspsError::InvalidConfig(format!("invalid mailing_date: {err}")))?;
            params.push(("mailingDate", formatted));
        }

        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let query = (!refs.is_empty()).then_some(refs.as_slice());
        let path = format!("/tracking/v3/tracking/{}", req.tracking_number);

        self.transport
            .request_json::<TrackingResponse, ()>(Method::GET, &path, query, None, None)
            .await
    }

    /// Registers email notifications for a tracking number
    /// (`POST /tracking/v3/tracking/{trackingNumber}/notifications`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `tracking_number` or `recipients` is empty.
    pub async fn subscribe_notifications(
        &self,
        tracking_number: &str,
        req: &TrackingNotificationRequest,
    ) -> Result<TrackingNotificationResponse> {
        validate_tracking_number(tracking_number)?;
        if req.recipients.is_empty() {
            return Err(UspsError::InvalidConfig(
                "at least one notification recipient is required".to_owned(),
            ));
        }
        let path = format!("/tracking/v3/tracking/{tracking_number}/notifications");
        self.transport
            .request_json(Method::POST, &path, None, Some(req), None)
            .await
    }

    /// Requests Proof of Delivery / Return Receipt Electronic
    /// (`POST /tracking/v3/tracking/{trackingNumber}/proof-of-delivery`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `tracking_number` or `recipients` is empty.
    pub async fn proof_of_delivery(
        &self,
        tracking_number: &str,
        req: &ProofOfDeliveryRequest,
    ) -> Result<ProofOfDeliveryResponse> {
        validate_tracking_number(tracking_number)?;
        if req.recipients.is_empty() {
            return Err(UspsError::InvalidConfig(
                "at least one recipient is required for proof of delivery".to_owned(),
            ));
        }
        let path = format!("/tracking/v3/tracking/{tracking_number}/proof-of-delivery");
        self.transport
            .request_json(Method::POST, &path, None, Some(req), None)
            .await
    }
}

/// Granularity level for `GET /tracking/v3/tracking/{trackingNumber}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TrackingExpand {
    /// Single-line summary tracking data.
    Summary,
    /// Full discrete event history, timestamps, and locations.
    Detail,
}

impl TrackingExpand {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Summary => "SUMMARY",
            Self::Detail => "DETAIL",
        }
    }
}

/// Query options for `GET /tracking/v3/tracking/{trackingNumber}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackingQuery {
    /// USPS tracking number (`IMpb` or barcode).
    pub tracking_number: String,
    /// Optional detail expansion level.
    pub expand: Option<TrackingExpand>,
    /// Optional destination 5-digit ZIP Code.
    pub destination_zip_code: Option<String>,
    /// Optional mailing date.
    pub mailing_date: Option<Date>,
}

impl TrackingQuery {
    /// Creates a new [`TrackingQuery`] for `tracking_number`.
    pub fn new(tracking_number: impl Into<String>) -> Self {
        Self {
            tracking_number: tracking_number.into(),
            expand: None,
            destination_zip_code: None,
            mailing_date: None,
        }
    }

    /// Sets the `expand` query parameter.
    #[must_use]
    pub const fn expand(mut self, expand: TrackingExpand) -> Self {
        self.expand = Some(expand);
        self
    }
}

/// Response from `GET /tracking/v3/tracking/{trackingNumber}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingResponse {
    /// Tracking number echoed by USPS.
    pub tracking_number: Option<String>,
    /// Unique tracking ID used for proof-of-delivery requests.
    #[serde(rename = "uniqueTrackingID")]
    pub unique_tracking_id: Option<String>,
    /// High-level delivery status summary.
    pub status_summary: Option<String>,
    /// Status category (e.g., `Delivered`, `In Transit`).
    pub status_category: Option<String>,
    /// Mail class description.
    pub mail_class: Option<String>,
    /// Destination city.
    pub destination_city: Option<String>,
    /// Destination state.
    pub destination_state: Option<String>,
    /// Destination ZIP Code.
    #[serde(rename = "destinationZIP")]
    pub destination_zip: Option<String>,
    /// Chronological tracking events (populated when `expand=DETAIL`).
    #[serde(default)]
    pub tracking_events: Vec<TrackingEvent>,
}

/// Individual scan/tracking event.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingEvent {
    /// Event timestamp string as returned by USPS.
    pub event_timestamp: Option<String>,
    /// Event type description.
    pub event_type: Option<String>,
    /// Event city.
    pub event_city: Option<String>,
    /// Event state.
    pub event_state: Option<String>,
    /// Event ZIP Code.
    #[serde(rename = "eventZIP")]
    pub event_zip: Option<String>,
    /// Event country.
    pub event_country: Option<String>,
}

/// Email recipient entry for tracking notifications and proof-of-delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRecipient {
    /// Recipient email address.
    pub email: String,
    /// Optional recipient first name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    /// Optional recipient last name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
}

/// Request payload for `POST /tracking/v3/tracking/{trackingNumber}/notifications`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingNotificationRequest {
    /// Notification types (e.g., `ALL`, `DELIVERY`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notify_event_types: Vec<String>,
    /// Email recipients.
    pub recipients: Vec<NotificationRecipient>,
}

/// Response from `POST /tracking/v3/tracking/{trackingNumber}/notifications`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingNotificationResponse {
    /// Return message or status.
    pub message: Option<String>,
}

/// Letter type for Proof of Delivery requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum LetterType {
    /// Standard Proof of Delivery letter.
    #[serde(rename = "PROOF_OF_DELIVERY")]
    ProofOfDelivery,
    /// Electronic Return Receipt.
    #[serde(rename = "RETURN_RECEIPT_ELECTRONIC")]
    ReturnReceiptElectronic,
}

/// Request payload for `POST /tracking/v3/tracking/{trackingNumber}/proof-of-delivery`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofOfDeliveryRequest {
    /// `uniqueTrackingID` obtained from a detail tracking response.
    #[serde(rename = "uniqueTrackingID")]
    pub unique_tracking_id: String,
    /// Mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub mailing_date: Option<Date>,
    /// Requested letter type.
    pub letter_type: LetterType,
    /// Email recipients.
    pub recipients: Vec<NotificationRecipient>,
}

/// Response from `POST /tracking/v3/tracking/{trackingNumber}/proof-of-delivery`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProofOfDeliveryResponse {
    /// Status message returned by USPS.
    pub message: Option<String>,
}

fn validate_tracking_number(num: &str) -> Result<()> {
    if num.trim().is_empty() {
        return Err(UspsError::InvalidConfig(
            "tracking_number must not be empty".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    async fn mock_client(server: &MockServer) -> UspsClient {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_trk",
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
    async fn tracking_get_detail_should_parse_events() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("GET"))
            .and(path("/tracking/v3/tracking/9400111899223344556677"))
            .and(query_param("expand", "DETAIL"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "trackingNumber": "9400111899223344556677",
                "uniqueTrackingID": "uid-1",
                "statusCategory": "Delivered",
                "trackingEvents": [
                    {
                        "eventType": "Delivered, Front Door/Porch",
                        "eventCity": "WASHINGTON",
                        "eventState": "DC",
                        "eventZIP": "20500"
                    }
                ]
            })))
            .mount(&server)
            .await;

        let res = client
            .tracking()
            .get(&TrackingQuery::new("9400111899223344556677").expand(TrackingExpand::Detail))
            .await
            .unwrap();

        assert_eq!(res.status_category.as_deref(), Some("Delivered"));
        assert_eq!(res.tracking_events.len(), 1);
    }

    #[tokio::test]
    async fn tracking_notifications_should_reject_empty_recipients() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let err = client
            .tracking()
            .subscribe_notifications(
                "9400111899223344556677",
                &TrackingNotificationRequest {
                    notify_event_types: vec!["ALL".to_owned()],
                    recipients: vec![],
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }
}
