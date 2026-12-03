//! Error types and USPS v3 error payload parsing.

use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use thiserror::Error;

/// Convenient result alias using [`UspsError`].
pub type Result<T> = std::result::Result<T, UspsError>;

/// Top-level error type returned by all `usps-v3-sdk` operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UspsError {
    /// Underlying HTTP transport or connection error.
    #[error("HTTP transport error: {0}")]
    Http(#[from] reqwest::Error),

    /// JSON serialization or deserialization error.
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    /// URL construction or parsing error.
    #[error("invalid URL: {0}")]
    Url(#[from] url::ParseError),

    /// OAuth 2.0 authentication or token refresh failure.
    #[error("authentication error ({error}): {}", description.as_deref().unwrap_or("no description"))]
    Auth {
        /// HTTP status code returned by the token endpoint, if available.
        status: Option<u16>,
        /// OAuth 2.0 error code (e.g., `invalid_client`).
        error: String,
        /// Optional human-readable error description.
        description: Option<String>,
    },

    /// Structured error returned by a USPS v3 resource endpoint.
    #[error("USPS API error (HTTP {}): {}", .0.status, .0.message)]
    Api(ApiError),

    /// Rate limit exceeded (`HTTP 429 Too Many Requests`) after retries exhausted.
    #[error("rate limited by USPS API: {message}")]
    RateLimited {
        /// Parsed `Retry-After` duration, if provided by the server.
        retry_after: Option<Duration>,
        /// Error message from the server or fallback summary.
        message: String,
    },

    /// Invalid SDK configuration or caller-supplied input.
    #[error("invalid configuration or input: {0}")]
    InvalidConfig(String),

    /// Unexpected or malformed response from USPS API.
    #[error("unexpected API response: {0}")]
    InvalidResponse(String),
}

/// Structured error payload returned by USPS v3 resource endpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    /// HTTP status code.
    pub status: u16,
    /// USPS `apiVersion` field, if present.
    pub api_version: Option<String>,
    /// Top-level USPS error code string, if present.
    pub code: Option<String>,
    /// Human-readable error summary.
    pub message: String,
    /// Detailed sub-errors returned in `error.errors`.
    pub details: Vec<ApiErrorDetail>,
}

/// Individual sub-error entry inside a USPS v3 error response.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ApiErrorDetail {
    /// HTTP status echoed by the sub-error.
    pub status: Option<String>,
    /// Machine-readable USPS sub-error code.
    pub code: Option<String>,
    /// Short title describing the error.
    pub title: Option<String>,
    /// Detailed explanation of the error.
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct UspsErrorEnvelope {
    api_version: Option<String>,
    error: UspsErrorBody,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct UspsErrorBody {
    code: Option<String>,
    message: Option<String>,
    #[serde(default)]
    errors: Vec<ApiErrorDetail>,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorBody {
    error: String,
    error_description: Option<String>,
}

/// Parses an OAuth 2.0 `/oauth2/v3/token` error response body.
pub(crate) fn parse_oauth_error(status: StatusCode, body: &str) -> UspsError {
    if let Ok(parsed) = serde_json::from_str::<OAuthErrorBody>(body) {
        return UspsError::Auth {
            status: Some(status.as_u16()),
            error: parsed.error,
            description: parsed.error_description,
        };
    }

    UspsError::Auth {
        status: Some(status.as_u16()),
        error: format!("http_{}", status.as_u16()),
        description: non_empty_trimmed(body),
    }
}

/// Parses a USPS v3 resource endpoint error response body.
#[allow(dead_code)]
pub(crate) fn parse_api_error(
    status: StatusCode,
    body: &str,
    retry_after: Option<Duration>,
) -> UspsError {
    if status == StatusCode::TOO_MANY_REQUESTS {
        let message = serde_json::from_str::<UspsErrorEnvelope>(body)
            .ok()
            .and_then(|env| env.error.message)
            .or_else(|| non_empty_trimmed(body))
            .unwrap_or_else(|| "Too Many Requests".to_owned());
        return UspsError::RateLimited {
            retry_after,
            message,
        };
    }

    if let Ok(env) = serde_json::from_str::<UspsErrorEnvelope>(body) {
        let message = env
            .error
            .message
            .unwrap_or_else(|| status.canonical_reason().unwrap_or("API error").to_owned());
        return UspsError::Api(ApiError {
            status: status.as_u16(),
            api_version: env.api_version,
            code: env.error.code,
            message,
            details: env.error.errors,
        });
    }

    let fallback = non_empty_trimmed(body)
        .unwrap_or_else(|| status.canonical_reason().unwrap_or("API error").to_owned());

    UspsError::Api(ApiError {
        status: status.as_u16(),
        api_version: None,
        code: None,
        message: fallback,
        details: Vec::new(),
    })
}

#[allow(dead_code)]
fn non_empty_trimmed(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_api_error_should_extract_usps_envelope() {
        let json = r#"{
            "apiVersion": "3.0",
            "error": {
                "code": "400",
                "message": "The request body is invalid or malformed.",
                "errors": [
                    {
                        "status": "400",
                        "code": "INVALID_ZIP",
                        "title": "Invalid ZIP Code",
                        "detail": "ZIPCode must be 5 digits."
                    }
                ]
            }
        }"#;

        let err = parse_api_error(StatusCode::BAD_REQUEST, json, None);
        match err {
            UspsError::Api(api) => {
                assert_eq!(api.status, 400);
                assert_eq!(api.api_version.as_deref(), Some("3.0"));
                assert_eq!(api.code.as_deref(), Some("400"));
                assert_eq!(api.message, "The request body is invalid or malformed.");
                assert_eq!(api.details.len(), 1);
                assert_eq!(api.details[0].code.as_deref(), Some("INVALID_ZIP"));
            }
            other => panic!("expected Api error, got {other:?}"),
        }
    }

    #[test]
    fn parse_api_error_should_map_429_to_rate_limited() {
        let err = parse_api_error(
            StatusCode::TOO_MANY_REQUESTS,
            r#"{"error":{"message":"Quota exceeded"}}"#,
            Some(Duration::from_secs(5)),
        );
        match err {
            UspsError::RateLimited {
                retry_after,
                message,
            } => {
                assert_eq!(retry_after, Some(Duration::from_secs(5)));
                assert_eq!(message, "Quota exceeded");
            }
            other => panic!("expected RateLimited error, got {other:?}"),
        }
    }

    #[test]
    fn parse_oauth_error_should_extract_oauth_fields() {
        let err = parse_oauth_error(
            StatusCode::UNAUTHORIZED,
            r#"{"error":"invalid_client","error_description":"Client authentication failed"}"#,
        );
        match err {
            UspsError::Auth {
                status,
                error,
                description,
            } => {
                assert_eq!(status, Some(401));
                assert_eq!(error, "invalid_client");
                assert_eq!(description.as_deref(), Some("Client authentication failed"));
            }
            other => panic!("expected Auth error, got {other:?}"),
        }
    }
}
