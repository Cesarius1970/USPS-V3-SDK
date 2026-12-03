//! USPS Locations v3 API (`/locations/v3/*`).

use reqwest::Method;
use serde::Deserialize;

use crate::addresses::validate_zip5;
use crate::error::{Result, UspsError};
use crate::transport::Transport;

/// Client handle for USPS Locations v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct LocationsClient<'a> {
    transport: &'a Transport,
}

impl<'a> LocationsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Searches commercial drop-off entry facilities (`GET /locations/v3/dropoff-locations`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if required parameters are invalid,
    /// or [`UspsError::Api`] / [`UspsError::Http`] on failure.
    pub async fn dropoff_locations(
        &self,
        req: &DropoffLocationsRequest,
    ) -> Result<Vec<DropoffLocation>> {
        req.validate()?;
        let mut params: Vec<(&str, &str)> = vec![
            ("mailClass", req.mail_class.as_str()),
            ("destinationZIPCode", req.destination_zip_code.as_str()),
        ];
        if let Some(cat) = &req.processing_category {
            params.push(("processingCategory", cat.as_str()));
        }
        if let Some(pal) = &req.palletized {
            params.push(("palletized", pal.as_str()));
        }

        self.transport
            .request_json::<Vec<DropoffLocation>, ()>(
                Method::GET,
                "/locations/v3/dropoff-locations",
                Some(&params),
                None,
                None,
            )
            .await
    }

    /// Searches retail Post Office locations near a ZIP Code (`GET /locations/v3/post-office-locations`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `zip_code` is invalid.
    pub async fn post_office_locations(
        &self,
        req: &PostOfficeLocationsRequest,
    ) -> Result<PostOfficeLocationsResponse> {
        validate_zip5(&req.zip_code)?;
        let mut params: Vec<(&str, String)> = vec![("ZIPCode", req.zip_code.clone())];
        if let Some(radius) = req.radius {
            params.push(("radius", radius.to_string()));
        }
        if let Some(limit) = req.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(offset) = req.offset {
            params.push(("offset", offset.to_string()));
        }
        let refs: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();

        self.transport
            .request_json::<PostOfficeLocationsResponse, ()>(
                Method::GET,
                "/locations/v3/post-office-locations",
                Some(&refs),
                None,
                None,
            )
            .await
    }
}

/// Request parameters for `GET /locations/v3/dropoff-locations`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropoffLocationsRequest {
    /// Mail class (e.g., `PARCEL_SELECT`, `PRIORITY_MAIL`, `BOUND_PRINTED_MATTER`).
    pub mail_class: String,
    /// Five-digit destination ZIP Code.
    pub destination_zip_code: String,
    /// Optional processing category (e.g., `MACHINABLE`, `FLATS`, `IRREGULAR`).
    pub processing_category: Option<String>,
    /// Optional palletized indicator (`BOTH`, `TRUE`, `FALSE`).
    pub palletized: Option<String>,
}

impl DropoffLocationsRequest {
    /// Creates a new [`DropoffLocationsRequest`].
    pub fn new(mail_class: impl Into<String>, destination_zip_code: impl Into<String>) -> Self {
        Self {
            mail_class: mail_class.into(),
            destination_zip_code: destination_zip_code.into(),
            processing_category: None,
            palletized: None,
        }
    }

    fn validate(&self) -> Result<()> {
        if self.mail_class.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "mail_class must not be empty".to_owned(),
            ));
        }
        validate_zip5(&self.destination_zip_code)
    }
}

/// Commercial drop-off facility returned by `/locations/v3/dropoff-locations`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropoffLocation {
    /// Facility type (e.g., `DDU`, `SCF`, `NDC`).
    pub facility_type: Option<String>,
    /// Facility display name.
    pub facility_name: Option<String>,
    /// Street address.
    pub street_address: Option<String>,
    /// City name.
    pub city: Option<String>,
    /// Two-letter state abbreviation.
    pub state: Option<String>,
    /// ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: Option<String>,
}

/// Request parameters for `GET /locations/v3/post-office-locations`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostOfficeLocationsRequest {
    /// Five-digit center ZIP Code.
    pub zip_code: String,
    /// Search radius in miles.
    pub radius: Option<u32>,
    /// Optional maximum results per page.
    pub limit: Option<u32>,
    /// Optional pagination offset.
    pub offset: Option<u32>,
}

impl PostOfficeLocationsRequest {
    /// Creates a new [`PostOfficeLocationsRequest`] for a 5-digit ZIP Code.
    pub fn new(zip_code: impl Into<String>) -> Self {
        Self {
            zip_code: zip_code.into(),
            radius: None,
            limit: None,
            offset: None,
        }
    }

    /// Sets the search radius in miles.
    #[must_use]
    pub const fn radius(mut self, miles: u32) -> Self {
        self.radius = Some(miles);
        self
    }
}

/// Response from `GET /locations/v3/post-office-locations`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostOfficeLocationsResponse {
    /// Matching retail Post Office facilities.
    #[serde(default)]
    pub locations: Vec<PostOfficeLocation>,
}

/// Individual retail Post Office location entry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostOfficeLocation {
    /// Facility identifier.
    pub location_id: Option<String>,
    /// Facility name.
    pub location_name: Option<String>,
    /// Location type (e.g., `POST_OFFICE`).
    pub location_type: Option<String>,
    /// Distance from search center in miles.
    pub distance: Option<f64>,
    /// Street address.
    pub street_address: Option<String>,
    /// City name.
    pub city: Option<String>,
    /// State abbreviation.
    pub state: Option<String>,
    /// Five-digit ZIP Code.
    #[serde(rename = "ZIPCode")]
    pub zip_code: Option<String>,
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
                "access_token": "tok_loc",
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
    async fn post_office_locations_should_parse_locations_list() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("GET"))
            .and(path("/locations/v3/post-office-locations"))
            .and(query_param("ZIPCode", "10463"))
            .and(query_param("radius", "5"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "locations": [
                    {
                        "locationID": "1379210",
                        "locationName": "KINGSBRIDGE",
                        "locationType": "POST_OFFICE",
                        "distance": 0.4,
                        "city": "BRONX",
                        "state": "NY",
                        "ZIPCode": "10463"
                    }
                ]
            })))
            .mount(&server)
            .await;

        let res = client
            .locations()
            .post_office_locations(&PostOfficeLocationsRequest::new("10463").radius(5))
            .await
            .unwrap();

        assert_eq!(res.locations.len(), 1);
        assert_eq!(
            res.locations[0].location_name.as_deref(),
            Some("KINGSBRIDGE")
        );
    }

    #[tokio::test]
    async fn dropoff_locations_should_reject_empty_mail_class() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let err = client
            .locations()
            .dropoff_locations(&DropoffLocationsRequest::new("", "30343"))
            .await
            .unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }
}
