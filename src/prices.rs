//! USPS Domestic Prices (`/prices/v3/*`) and International Prices
//! (`/international-prices/v3/*`) APIs.

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::addresses::validate_zip5;
use crate::error::{Result, UspsError};
use crate::transport::Transport;

/// Client handle for USPS Domestic and International Prices v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct PricesClient<'a> {
    transport: &'a Transport,
}

impl<'a> PricesClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Queries domestic base postage rates (`POST /prices/v3/base-rates/search`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] on invalid ZIPs/weight, or API/HTTP errors.
    pub async fn domestic_base_rates(&self, req: &DomesticRatesRequest) -> Result<RatesResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/prices/v3/base-rates/search",
                None,
                Some(req),
                None,
            )
            .await
    }

    /// Queries domestic total postage rates including extra services
    /// (`POST /prices/v3/total-rates/search`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] on invalid ZIPs/weight, or API/HTTP errors.
    pub async fn domestic_total_rates(&self, req: &DomesticRatesRequest) -> Result<RatesResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/prices/v3/total-rates/search",
                None,
                Some(req),
                None,
            )
            .await
    }

    /// Queries international base postage rates (`POST /international-prices/v3/base-rates/search`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] on invalid origin ZIP, country code, or weight.
    pub async fn international_base_rates(
        &self,
        req: &InternationalRatesRequest,
    ) -> Result<RatesResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/international-prices/v3/base-rates/search",
                None,
                Some(req),
                None,
            )
            .await
    }

    /// Queries international total postage rates
    /// (`POST /international-prices/v3/total-rates/search`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] on invalid origin ZIP, country code, or weight.
    pub async fn international_total_rates(
        &self,
        req: &InternationalRatesRequest,
    ) -> Result<RatesResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/international-prices/v3/total-rates/search",
                None,
                Some(req),
                None,
            )
            .await
    }
}

/// Request payload for domestic rate searches (`/prices/v3/*`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomesticRatesRequest {
    /// Five-digit origin ZIP Code.
    #[serde(rename = "originZIPCode")]
    pub origin_zip_code: String,
    /// Five-digit destination ZIP Code.
    #[serde(rename = "destinationZIPCode")]
    pub destination_zip_code: String,
    /// Package weight in pounds.
    pub weight: f64,
    /// Package length in inches.
    pub length: f64,
    /// Package width in inches.
    pub width: f64,
    /// Package height in inches.
    pub height: f64,
    /// Optional mail class (e.g., `PRIORITY_MAIL`, `GROUND_ADVANTAGE`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_class: Option<String>,
    /// Optional processing category (`MACHINABLE`, `NON_MACHINABLE`, `FLATS`, `LETTERS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processing_category: Option<String>,
    /// Optional rate indicator (e.g., `CP`, `DR`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_indicator: Option<String>,
    /// Optional price type (`RETAIL`, `COMMERCIAL`, `CONTRACT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_type: Option<String>,
    /// Optional mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub mailing_date: Option<Date>,
    /// Optional extra service codes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_services: Vec<u32>,
}

impl DomesticRatesRequest {
    /// Creates a new [`DomesticRatesRequest`] with required dimensions and weight.
    pub fn new(
        origin_zip_code: impl Into<String>,
        destination_zip_code: impl Into<String>,
        weight: f64,
        length: f64,
        width: f64,
        height: f64,
    ) -> Self {
        Self {
            origin_zip_code: origin_zip_code.into(),
            destination_zip_code: destination_zip_code.into(),
            weight,
            length,
            width,
            height,
            mail_class: None,
            processing_category: None,
            rate_indicator: None,
            price_type: None,
            mailing_date: None,
            extra_services: Vec::new(),
        }
    }

    fn validate(&self) -> Result<()> {
        validate_zip5(&self.origin_zip_code)?;
        validate_zip5(&self.destination_zip_code)?;
        if self.weight <= 0.0 || !self.weight.is_finite() {
            return Err(UspsError::InvalidConfig(
                "weight must be a positive finite number".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Request payload for international rate searches (`/international-prices/v3/*`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternationalRatesRequest {
    /// Five-digit US origin ZIP Code.
    #[serde(rename = "originZIPCode")]
    pub origin_zip_code: String,
    /// Two-letter ISO 3166-1 alpha-2 destination country code.
    pub destination_country_code: String,
    /// Package weight in pounds.
    pub weight: f64,
    /// Package length in inches.
    pub length: f64,
    /// Package width in inches.
    pub width: f64,
    /// Package height in inches.
    pub height: f64,
    /// Optional international mail class (e.g., `PRIORITY_MAIL_INTERNATIONAL`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_class: Option<String>,
    /// Optional foreign postal code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreign_postal_code: Option<String>,
    /// Optional mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub mailing_date: Option<Date>,
}

impl InternationalRatesRequest {
    /// Creates a new [`InternationalRatesRequest`].
    pub fn new(
        origin_zip_code: impl Into<String>,
        destination_country_code: impl Into<String>,
        weight: f64,
        length: f64,
        width: f64,
        height: f64,
    ) -> Self {
        Self {
            origin_zip_code: origin_zip_code.into(),
            destination_country_code: destination_country_code.into(),
            weight,
            length,
            width,
            height,
            mail_class: None,
            foreign_postal_code: None,
            mailing_date: None,
        }
    }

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
        if self.weight <= 0.0 || !self.weight.is_finite() {
            return Err(UspsError::InvalidConfig(
                "weight must be a positive finite number".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Response returned by USPS base-rates and total-rates search endpoints.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatesResponse {
    /// Total base + extra service price when returned at top level.
    pub total_base_price: Option<f64>,
    /// Individual rate options returned by the search.
    #[serde(default)]
    pub rate_options: Vec<RateOption>,
}

/// Individual rate option entry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateOption {
    /// Total price for this option (when returned on total-rates).
    pub total_price: Option<f64>,
    /// Total base price for this option.
    pub total_base_price: Option<f64>,
    /// Included rate details.
    #[serde(default)]
    pub rates: Vec<RateDetail>,
    /// Extra services priced with this option.
    #[serde(default)]
    pub extra_services: Vec<ExtraServiceRate>,
}

/// Detailed rate line item.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateDetail {
    /// Mail class identifier.
    pub mail_class: Option<String>,
    /// Rate description.
    pub description: Option<String>,
    /// Price in USD.
    pub price: Option<f64>,
    /// Pricing zone.
    pub zone: Option<String>,
    /// SKU identifier.
    #[serde(rename = "SKU")]
    pub sku: Option<String>,
}

/// Extra service pricing entry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraServiceRate {
    /// Numeric extra service code.
    pub extra_service: Option<u32>,
    /// Service name.
    pub name: Option<String>,
    /// Service price in USD.
    pub price: Option<f64>,
}

mod opt_iso_date {
    use serde::{Serializer, ser::Error};
    use time::Date;
    use time::format_description::well_known::Iso8601;

    // Serde's `with` contract requires `&Option<T>` by reference.
    #[expect(clippy::ref_option, clippy::trivially_copy_pass_by_ref)]
    pub fn serialize<S>(value: &Option<Date>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(date) => {
                let formatted = date.format(&Iso8601::DATE).map_err(S::Error::custom)?;
                serializer.serialize_str(&formatted)
            }
            None => serializer.serialize_none(),
        }
    }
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
                "access_token": "tok_price",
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
    async fn domestic_total_rates_should_post_and_parse_response() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("POST"))
            .and(path("/prices/v3/total-rates/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "totalBasePrice": 11.35,
                "rateOptions": [
                    {
                        "totalPrice": 11.35,
                        "totalBasePrice": 11.35,
                        "rates": [
                            {
                                "mailClass": "PRIORITY_MAIL",
                                "description": "Priority Mail Cubic",
                                "price": 11.35,
                                "zone": "8"
                            }
                        ],
                        "extraServices": []
                    }
                ]
            })))
            .mount(&server)
            .await;

        let mut req = DomesticRatesRequest::new("10001", "90210", 2.5, 10.0, 5.0, 3.0);
        req.mailing_date = Some(Date::from_calendar_date(2026, Month::June, 6).unwrap());

        let res = client.prices().domestic_total_rates(&req).await.unwrap();
        assert_eq!(res.rate_options.len(), 1);
        assert_eq!(res.rate_options[0].total_price, Some(11.35));
    }

    #[tokio::test]
    async fn international_base_rates_should_reject_bad_country_code() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let req = InternationalRatesRequest::new("10001", "USA", 1.0, 6.0, 4.0, 2.0);
        let err = client
            .prices()
            .international_base_rates(&req)
            .await
            .unwrap_err();
        assert!(matches!(err, UspsError::InvalidConfig(_)));
    }
}
