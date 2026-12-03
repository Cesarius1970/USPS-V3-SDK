//! USPS Domestic Labels (`/labels/v3/*`) and International Labels
//! (`/international-labels/v3/*`) APIs, including binary/multipart payload helpers.

use reqwest::Method;
use reqwest::header::{ACCEPT, HeaderMap, HeaderName, HeaderValue};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use time::Date;

use crate::error::{Result, UspsError};
use crate::serde_helpers::opt_iso_date;
use crate::transport::Transport;

const PAYMENT_TOKEN_HEADER: &str = "X-Payment-Authorization-Token";

/// Client handle for USPS Domestic & International Labels v3 endpoints.
#[derive(Debug, Clone, Copy)]
pub struct LabelsClient<'a> {
    transport: &'a Transport,
}

impl<'a> LabelsClient<'a> {
    pub(crate) const fn new(transport: &'a Transport) -> Self {
        Self { transport }
    }

    /// Creates a domestic shipping label and returns parsed JSON metadata + base64 image
    /// (`POST /labels/v3/label`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `payment_token` cannot form a valid header,
    /// or API/HTTP errors.
    pub async fn create_domestic(
        &self,
        payment_token: &SecretString,
        req: &DomesticLabelRequest,
    ) -> Result<LabelResponse> {
        let headers = payment_headers(payment_token, Some("application/json"))?;
        self.transport
            .request_json(
                Method::POST,
                "/labels/v3/label",
                None,
                Some(req),
                Some(&headers),
            )
            .await
    }

    /// Creates a domestic shipping label with a custom `Accept` header (e.g., `application/pdf`,
    /// `image/png`, `application/zpl`, or `multipart/mixed`) and returns raw bytes + `Content-Type`.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if headers are invalid, or API/HTTP errors.
    pub async fn create_domestic_raw(
        &self,
        payment_token: &SecretString,
        accept: &str,
        req: &DomesticLabelRequest,
    ) -> Result<RawLabelResponse> {
        let headers = payment_headers(payment_token, Some(accept))?;
        let (content_type, bytes) = self
            .transport
            .execute_with_content_type(
                Method::POST,
                "/labels/v3/label",
                None,
                Some(req),
                Some(&headers),
            )
            .await?;
        Ok(RawLabelResponse {
            content_type,
            bytes,
        })
    }

    /// Cancels/refunds a domestic shipping label (`DELETE /labels/v3/label/{trackingNumber}`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `tracking_number` is empty.
    pub async fn cancel_domestic(
        &self,
        payment_token: &SecretString,
        tracking_number: &str,
    ) -> Result<CancelLabelResponse> {
        validate_tracking(tracking_number)?;
        let headers = payment_headers(payment_token, None)?;
        let path = format!("/labels/v3/label/{tracking_number}");
        self.transport
            .request_json::<CancelLabelResponse, ()>(
                Method::DELETE,
                &path,
                None,
                None,
                Some(&headers),
            )
            .await
    }

    /// Creates an international shipping label and customs documentation
    /// (`POST /international-labels/v3/international-label`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if headers are invalid, or API/HTTP errors.
    pub async fn create_international(
        &self,
        payment_token: &SecretString,
        req: &InternationalLabelRequest,
    ) -> Result<LabelResponse> {
        let headers = payment_headers(payment_token, Some("application/json"))?;
        self.transport
            .request_json(
                Method::POST,
                "/international-labels/v3/international-label",
                None,
                Some(req),
                Some(&headers),
            )
            .await
    }

    /// Creates an international shipping label with a custom `Accept` header and returns raw bytes.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if headers are invalid, or API/HTTP errors.
    pub async fn create_international_raw(
        &self,
        payment_token: &SecretString,
        accept: &str,
        req: &InternationalLabelRequest,
    ) -> Result<RawLabelResponse> {
        let headers = payment_headers(payment_token, Some(accept))?;
        let (content_type, bytes) = self
            .transport
            .execute_with_content_type(
                Method::POST,
                "/international-labels/v3/international-label",
                None,
                Some(req),
                Some(&headers),
            )
            .await?;
        Ok(RawLabelResponse {
            content_type,
            bytes,
        })
    }

    /// Cancels/refunds an international shipping label
    /// (`DELETE /international-labels/v3/international-label/{trackingNumber}`).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidConfig`] if `tracking_number` is empty.
    pub async fn cancel_international(
        &self,
        payment_token: &SecretString,
        tracking_number: &str,
    ) -> Result<CancelLabelResponse> {
        validate_tracking(tracking_number)?;
        let headers = payment_headers(payment_token, None)?;
        let path = format!("/international-labels/v3/international-label/{tracking_number}");
        self.transport
            .request_json::<CancelLabelResponse, ()>(
                Method::DELETE,
                &path,
                None,
                None,
                Some(&headers),
            )
            .await
    }
}

/// Output image format requested for a shipping label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum LabelImageType {
    /// Portable Document Format (`PDF`).
    #[serde(rename = "PDF")]
    Pdf,
    /// Tagged Image File Format (`TIFF`).
    #[serde(rename = "TIFF")]
    Tiff,
    /// Portable Network Graphics (`PNG`).
    #[serde(rename = "PNG")]
    Png,
    /// JPEG (`JPG`).
    #[serde(rename = "JPG")]
    Jpg,
    /// Zebra Programming Language 203 DPI (`ZPL203DPI`).
    #[serde(rename = "ZPL203DPI")]
    Zpl203Dpi,
    /// Zebra Programming Language 300 DPI (`ZPL300DPI`).
    #[serde(rename = "ZPL300DPI")]
    Zpl300Dpi,
}

/// Address block for domestic and international label requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelAddress {
    /// Recipient or sender first name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    /// Recipient or sender last name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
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
    /// State or province.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// US 5-digit ZIP Code.
    #[serde(rename = "ZIPCode", skip_serializing_if = "Option::is_none")]
    pub zip_code: Option<String>,
    /// International postal code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postal_code: Option<String>,
    /// ISO 3166-1 alpha-2 country code (for international destination).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
}

/// Package dimensions, weight, and mail class for label generation.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelPackageDescription {
    /// Mail class (e.g., `PRIORITY_MAIL`, `USPS_GROUND_ADVANTAGE`).
    pub mail_class: String,
    /// Rate indicator (e.g., `SP`, `CP`).
    pub rate_indicator: String,
    /// Processing category (`MACHINABLE`, `NON_MACHINABLE`, `FLATS`).
    pub processing_category: String,
    /// Weight in pounds.
    pub weight: f64,
    /// Length in inches.
    pub length: f64,
    /// Width in inches.
    pub width: f64,
    /// Height in inches.
    pub height: f64,
    /// Optional mailing date (`YYYY-MM-DD`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "opt_iso_date"
    )]
    pub mailing_date: Option<Date>,
}

/// Image format options for label generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelImageInfo {
    /// Desired image format.
    pub image_type: LabelImageType,
    /// Label layout (e.g., `"4X6LABEL"`).
    pub label_type: String,
}

/// Request payload for `POST /labels/v3/label`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DomesticLabelRequest {
    /// Optional image preferences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_info: Option<LabelImageInfo>,
    /// Destination address.
    pub to_address: LabelAddress,
    /// Origin/return address.
    pub from_address: LabelAddress,
    /// Package dimensions and service parameters.
    pub package_description: LabelPackageDescription,
}

/// Customs item line for international label requests.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomsItem {
    /// Item description.
    pub item_description: String,
    /// Quantity of items.
    pub quantity: u32,
    /// Unit weight in pounds.
    pub weight: f64,
    /// Unit value in USD.
    pub value: f64,
    /// Optional Harmonized System tariff number.
    #[serde(rename = "HSTariffNumber", skip_serializing_if = "Option::is_none")]
    pub hs_tariff_number: Option<String>,
    /// Two-letter ISO origin country code.
    pub country_of_origin: String,
}

/// Customs form metadata for international labels.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomsForm {
    /// Contents category (e.g., `"MERCHANDISE"`, `"GIFT"`, `"DOCUMENTS"`).
    pub content_type: String,
    /// Customs line items.
    pub customs_contents: Vec<CustomsItem>,
}

/// Request payload for `POST /international-labels/v3/international-label`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InternationalLabelRequest {
    /// Optional image preferences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_info: Option<LabelImageInfo>,
    /// Foreign destination address.
    pub to_address: LabelAddress,
    /// US origin/return address.
    pub from_address: LabelAddress,
    /// Package dimensions and international service parameters.
    pub package_description: LabelPackageDescription,
    /// Required customs declaration.
    pub customs_form: CustomsForm,
}

/// JSON response returned by domestic and international label creation endpoints.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelResponse {
    /// Assigned USPS tracking number.
    pub tracking_number: Option<String>,
    /// Total postage charged in USD.
    pub postage: Option<f64>,
    /// Base64-encoded label image (when returned inline in JSON).
    pub label_image: Option<String>,
}

impl LabelResponse {
    /// Decodes the base64-encoded `label_image` field into raw binary bytes (PDF, PNG, ZPL, etc.).
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidResponse`] if `label_image` is not valid base64.
    pub fn decode_label_image(&self) -> Result<Option<Vec<u8>>> {
        self.label_image.as_deref().map(decode_base64).transpose()
    }
}

/// Raw binary or multipart response returned by `*_raw` label methods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawLabelResponse {
    /// `Content-Type` header returned by USPS (e.g., `application/pdf`, `multipart/mixed; boundary=...`).
    pub content_type: Option<String>,
    /// Raw response payload bytes.
    pub bytes: Vec<u8>,
}

/// Individual part extracted from a `multipart/mixed` response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipartPart {
    /// Part `Content-Type` header value, if present.
    pub content_type: Option<String>,
    /// Raw bytes of this part.
    pub body: Vec<u8>,
}

impl RawLabelResponse {
    /// Parses a `multipart/mixed` response body into its individual parts.
    ///
    /// # Errors
    ///
    /// Returns [`UspsError::InvalidResponse`] if `content_type` has no `boundary=` parameter
    /// or the multipart framing is malformed.
    pub fn multipart_parts(&self) -> Result<Vec<MultipartPart>> {
        let ct = self.content_type.as_deref().ok_or_else(|| {
            UspsError::InvalidResponse(
                "missing Content-Type header for multipart response".to_owned(),
            )
        })?;
        let boundary = extract_boundary(ct).ok_or_else(|| {
            UspsError::InvalidResponse(format!("missing multipart boundary in '{ct}'"))
        })?;
        parse_multipart(&self.bytes, boundary)
    }
}

/// Response returned when canceling a domestic or international label.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelLabelResponse {
    /// Canceled tracking number.
    pub tracking_number: Option<String>,
    /// Cancellation/refund status.
    pub status: Option<String>,
}

fn payment_headers(payment_token: &SecretString, accept: Option<&str>) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    let name = HeaderName::from_static("x-payment-authorization-token");
    let value = HeaderValue::from_str(payment_token.expose_secret()).map_err(|err| {
        UspsError::InvalidConfig(format!("invalid {PAYMENT_TOKEN_HEADER} value: {err}"))
    })?;
    headers.insert(name, value);
    if let Some(acc) = accept {
        let acc_val = HeaderValue::from_str(acc)
            .map_err(|err| UspsError::InvalidConfig(format!("invalid Accept header: {err}")))?;
        headers.insert(ACCEPT, acc_val);
    }
    Ok(headers)
}

fn validate_tracking(num: &str) -> Result<()> {
    if num.trim().is_empty() {
        return Err(UspsError::InvalidConfig(
            "tracking_number must not be empty".to_owned(),
        ));
    }
    Ok(())
}

fn extract_boundary(content_type: &str) -> Option<&str> {
    for part in content_type.split(';').skip(1) {
        let trimmed = part.trim();
        if let Some(rest) = trimmed.strip_prefix("boundary=") {
            return Some(rest.trim_matches('"'));
        }
    }
    None
}

fn parse_multipart(body: &[u8], boundary: &str) -> Result<Vec<MultipartPart>> {
    let marker = format!("--{boundary}");
    let text = String::from_utf8_lossy(body);
    let mut parts = Vec::new();

    for chunk in text.split(&marker).skip(1) {
        let trimmed = chunk
            .strip_prefix("\r\n")
            .or_else(|| chunk.strip_prefix('\n'))
            .unwrap_or(chunk);
        if trimmed.starts_with("--") || trimmed.trim().is_empty() {
            continue;
        }
        let (raw_headers, payload) = trimmed
            .split_once("\r\n\r\n")
            .or_else(|| trimmed.split_once("\n\n"))
            .ok_or_else(|| {
                UspsError::InvalidResponse(
                    "malformed multipart section without header separator".to_owned(),
                )
            })?;

        let content_type = raw_headers.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("content-type")
                .then(|| v.trim().to_owned())
        });

        let clean_body = payload
            .strip_suffix("\r\n")
            .or_else(|| payload.strip_suffix('\n'))
            .unwrap_or(payload);

        parts.push(MultipartPart {
            content_type,
            body: clean_body.as_bytes().to_vec(),
        });
    }

    Ok(parts)
}

fn decode_base64(input: &str) -> Result<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err(UspsError::InvalidResponse(
            "invalid base64 length".to_owned(),
        ));
    }

    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks_exact(4) {
        let v0 = b64_val(chunk[0])?;
        let v1 = b64_val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';

        let v2 = if pad2 { 0 } else { b64_val(chunk[2])? };
        let v3 = if pad3 { 0 } else { b64_val(chunk[3])? };

        out.push((v0 << 2) | (v1 >> 4));
        if !pad2 {
            out.push((v1 << 4) | (v2 >> 2));
        }
        if !pad3 {
            out.push((v2 << 6) | v3);
        }
    }
    Ok(out)
}

fn b64_val(byte: u8) -> Result<u8> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(UspsError::InvalidResponse(format!(
            "invalid base64 byte: {byte}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::UspsClient;

    async fn mock_client(server: &MockServer) -> UspsClient {
        Mock::given(method("POST"))
            .and(path("/oauth2/v3/token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "tok_lbl",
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

    fn sample_domestic_req() -> DomesticLabelRequest {
        DomesticLabelRequest {
            image_info: Some(LabelImageInfo {
                image_type: LabelImageType::Pdf,
                label_type: "4X6LABEL".to_owned(),
            }),
            to_address: LabelAddress {
                first_name: Some("Alice".to_owned()),
                last_name: Some("Smith".to_owned()),
                firm: None,
                street_address: "1600 Pennsylvania Ave NW".to_owned(),
                secondary_address: None,
                city: "Washington".to_owned(),
                state: Some("DC".to_owned()),
                zip_code: Some("20500".to_owned()),
                postal_code: None,
                country_code: None,
            },
            from_address: LabelAddress {
                first_name: Some("Bob".to_owned()),
                last_name: Some("Jones".to_owned()),
                firm: None,
                street_address: "350 5th Ave".to_owned(),
                secondary_address: None,
                city: "New York".to_owned(),
                state: Some("NY".to_owned()),
                zip_code: Some("10118".to_owned()),
                postal_code: None,
                country_code: None,
            },
            package_description: LabelPackageDescription {
                mail_class: "PRIORITY_MAIL".to_owned(),
                rate_indicator: "SP".to_owned(),
                processing_category: "MACHINABLE".to_owned(),
                weight: 1.5,
                length: 10.0,
                width: 6.0,
                height: 4.0,
                mailing_date: None,
            },
        }
    }

    #[tokio::test]
    async fn domestic_label_create_and_decode_base64_should_work() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        Mock::given(method("POST"))
            .and(path("/labels/v3/label"))
            .and(header("x-payment-authorization-token", "pay_tok_1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "trackingNumber": "9400111899223344556677",
                "postage": 9.85,
                "labelImage": "JVBERi0xLjQ="
            })))
            .mount(&server)
            .await;

        let pay_tok = SecretString::from("pay_tok_1");
        let res = client
            .labels()
            .create_domestic(&pay_tok, &sample_domestic_req())
            .await
            .unwrap();

        assert_eq!(
            res.tracking_number.as_deref(),
            Some("9400111899223344556677")
        );
        let decoded = res.decode_label_image().unwrap().unwrap();
        assert_eq!(&decoded, b"%PDF-1.4");
    }

    #[tokio::test]
    async fn domestic_label_raw_multipart_should_split_parts() {
        let server = MockServer::start().await;
        let client = mock_client(&server).await;

        let multipart_body = "--b123\r\nContent-Type: application/json\r\n\r\n{\"trackingNumber\":\"9400\"}\r\n--b123\r\nContent-Type: application/pdf\r\n\r\n%PDF-1.4\r\n--b123--\r\n";

        Mock::given(method("POST"))
            .and(path("/labels/v3/label"))
            .and(header("accept", "multipart/mixed"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(multipart_body.as_bytes(), "multipart/mixed; boundary=b123"),
            )
            .mount(&server)
            .await;

        let pay_tok = SecretString::from("pay_tok_1");
        let raw = client
            .labels()
            .create_domestic_raw(&pay_tok, "multipart/mixed", &sample_domestic_req())
            .await
            .unwrap();

        let parts = raw.multipart_parts().unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].content_type.as_deref(), Some("application/json"));
        assert_eq!(parts[1].body, b"%PDF-1.4");
    }
}
