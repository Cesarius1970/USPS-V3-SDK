//! USPS Shipping Options v3 API (`/shipments/v3/options/*`).

use reqwest::Method;
use serde::{Deserialize, Serialize};
use time::Date;

use crate::error::{Result, UspsError};
use crate::serde_helpers::opt_iso_date;
use crate::transport::Transport;

/// Client handle for USPS Shipping Options v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct ShippingOptionsClient<'a> {
    transport: &'a Transport,
}

impl<'a> ShippingOptionsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Searches combined pricing and service standard shipping options
    /// (`POST /shipments/v3/options/search`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `pricing_options` is empty or
    /// `package_description.weight` is not positive.
    pub async fn search(&self, req: &ShippingOptionsRequest) -> Result<ShippingOptionsResponse> {
        req.validate()?;
        self.transport
            .request_json(
                Method::POST,
                "/shipments/v3/options/search",
                None,
                Some(req),
                None,
            )
            .await
    }
}

/// Payment account reference for commercial/contract shipping options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingPaymentAccount {
    /// Account type (e.g., `"EPS"`, `"PERMIT"`).
    pub account_type: String,
    /// Account number.
    pub account_number: String,
}

/// Pricing tier preference entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingOption {
    /// Price type (`"RETAIL"`, `"COMMERCIAL"`, `"CONTRACT"`).
    pub price_type: String,
    /// Optional payment account for commercial/contract rates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_account: Option<ShippingPaymentAccount>,
}

/// Package specification for shipping options search.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingPackageDescription {
    /// Weight in pounds.
    pub weight: f64,
    /// Length in inches.
    pub length: f64,
    /// Width in inches.
    pub width: f64,
    /// Height in inches.
    pub height: f64,
    /// Optional girth in inches.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub girth: Option<f64>,
    /// Optional mail class filter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_class: Option<String>,
    /// Optional extra service codes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_services: Vec<u32>,
    /// Optional planned mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub mailing_date: Option<Date>,
    /// Optional declared value in USD.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_value: Option<f64>,
}

/// Filter criterion for shipping options results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum ShippingFilter {
    /// Prioritize lowest price.
    #[serde(rename = "PRICE")]
    Price,
    /// Prioritize fastest delivery standard.
    #[serde(rename = "SERVICE_STANDARDS")]
    ServiceStandards,
}

/// Request payload for `POST /shipments/v3/options/search`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingOptionsRequest {
    /// Requested pricing tiers.
    pub pricing_options: Vec<PricingOption>,
    /// Origin 5-digit or 9-digit ZIP Code.
    #[serde(rename = "originZIPCode")]
    pub origin_zip_code: String,
    /// Destination 5-digit or 9-digit ZIP Code.
    #[serde(rename = "destinationZIPCode")]
    pub destination_zip_code: String,
    /// Optional destination entry facility type (e.g., `"NONE"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_entry_facility_type: Option<String>,
    /// Package dimensions, weight, and options.
    pub package_description: ShippingPackageDescription,
    /// Optional result filter (`PRICE` or `SERVICE_STANDARDS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping_filter: Option<ShippingFilter>,
}

impl ShippingOptionsRequest {
    fn validate(&self) -> Result<()> {
        if self.pricing_options.is_empty() {
            return Err(UspsError::InvalidConfig(
                "at least one pricing_option is required".to_owned(),
            ));
        }
        if self.origin_zip_code.trim().is_empty() || self.destination_zip_code.trim().is_empty() {
            return Err(UspsError::InvalidConfig(
                "origin_zip_code and destination_zip_code must not be empty".to_owned(),
            ));
        }
        if self.package_description.weight <= 0.0 || !self.package_description.weight.is_finite() {
            return Err(UspsError::InvalidConfig(
                "package_description.weight must be a positive finite number".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Response from `POST /shipments/v3/options/search`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingOptionsResponse {
    /// Available pricing and service standard options.
    #[serde(default)]
    pub pricing_options: Vec<ShippingOptionGroup>,
}

/// Group of shipping options for a requested price type.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingOptionGroup {
    /// Price type (`RETAIL`, `COMMERCIAL`, etc.).
    pub price_type: Option<String>,
    /// Matching options under this tier.
    #[serde(default)]
    pub options: Vec<ShippingOption>,
}

/// Individual shipping option combining price and delivery benchmark.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShippingOption {
    /// Mail class identifier.
    pub mail_class: Option<String>,
    /// Human-readable description.
    pub description: Option<String>,
    /// Total price in USD.
    pub total_price: Option<f64>,
    /// Delivery benchmark message (e.g., `"2 Days"`).
    pub service_standard_message: Option<String>,
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    #[tokio::test]
    async fn shipping_options_search_should_parse_options() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_opt",
                "expires_in": 3600
            })))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/shipments/v3/options/search"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "pricingOptions": [
                    {
                        "priceType": "COMMERCIAL",
                        "options": [
                            {
                                "mailClass": "PRIORITY_MAIL",
                                "description": "Priority Mail",
                                "totalPrice": 8.95,
                                "serviceStandardMessage": "2 Days"
                            }
                        ]
                    }
                ]
            })))
            .mount(&server)
            .await;

        let client = UspsClient::builder("id", "secret")
            .custom_base_url(&server.uri())
            .unwrap()
            .build()
            .unwrap();

        let res = client
            .shipping_options()
            .search(&ShippingOptionsRequest {
                pricing_options: vec![PricingOption {
                    price_type: "COMMERCIAL".to_owned(),
                    payment_account: None,
                }],
                origin_zip_code: "10001".to_owned(),
                destination_zip_code: "90210".to_owned(),
                destination_entry_facility_type: Some("NONE".to_owned()),
                package_description: ShippingPackageDescription {
                    weight: 1.0,
                    length: 6.0,
                    width: 4.0,
                    height: 2.0,
                    girth: None,
                    mail_class: Some("PRIORITY_MAIL".to_owned()),
                    extra_services: vec![],
                    mailing_date: None,
                    package_value: None,
                },
                shipping_filter: Some(ShippingFilter::Price),
            })
            .await
            .unwrap();

        assert_eq!(res.pricing_options.len(), 1);
        assert_eq!(res.pricing_options[0].options[0].total_price, Some(8.95));
    }
}
