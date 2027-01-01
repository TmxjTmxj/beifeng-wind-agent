//! Unified error model for production connectors.
//!
//! Supports:
//! - AuthError: Authentication failures
//! - TimeoutError: Request timeouts
//! - NetworkError: Connection and network issues
//! - ParseError: Data parsing failures
//! - RateLimitError: Rate limit exceeded
//! - UnknownError: Other errors

use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;

/// Error categories for classification
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCategory {
    /// Client authentication error
    Auth,
    /// Request timeout
    Timeout,
    /// Network connectivity issue
    Network,
    /// Data parsing/decoding error
    Parse,
    /// Rate limit exceeded
    RateLimit,
    /// Server-side error
    Server,
    /// Unknown/error not categorized
    Unknown,
}

impl fmt::Display for ErrorCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorCategory::Auth => write!(f, "AUTH"),
            ErrorCategory::Timeout => write!(f, "TIMEOUT"),
            ErrorCategory::Network => write!(f, "NETWORK"),
            ErrorCategory::Parse => write!(f, "PARSE"),
            ErrorCategory::RateLimit => write!(f, "RATE_LIMIT"),
            ErrorCategory::Server => write!(f, "SERVER"),
            ErrorCategory::Unknown => write!(f, "UNKNOWN"),
        }
    }
}

/// Error codes for structured error handling
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    // Authentication errors
    InvalidApiKey,
    ExpiredToken,
    InvalidToken,
    InvalidBasicAuth,
    TokenExpired,
    TokenRefreshFailed,

    // Timeout errors
    ConnectTimeout,
    ReadTimeout,
    WriteTimeout,
    TotalTimeout,

    // Network errors
    ConnectionRefused,
    ConnectionReset,
    ConnectionAborted,
    NotFound,
    DnsError,
    SslError,
    ProxyError,

    // Parse errors
    InvalidJson,
    InvalidXml,
    InvalidYaml,
    MissingField,
    TypeMismatch,
    InvalidDataFormat,

    // Rate limit errors
    RateLimitExceeded,
    RateLimitResetSoon,

    // Server errors
    InternalServerError,
    ServiceUnavailable,
    GatewayTimeout,
    BadGateway,
    Http2Error,

    // Unknown
    UnknownError,
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorCode::InvalidApiKey => write!(f, "INVALID_API_KEY"),
            ErrorCode::ExpiredToken => write!(f, "EXPIRED_TOKEN"),
            ErrorCode::InvalidToken => write!(f, "INVALID_TOKEN"),
            ErrorCode::InvalidBasicAuth => write!(f, "INVALID_BASIC_AUTH"),
            ErrorCode::TokenExpired => write!(f, "TOKEN_EXPIRED"),
            ErrorCode::TokenRefreshFailed => write!(f, "TOKEN_REFRESH_FAILED"),
            ErrorCode::ConnectTimeout => write!(f, "CONNECT_TIMEOUT"),
            ErrorCode::ReadTimeout => write!(f, "READ_TIMEOUT"),
            ErrorCode::WriteTimeout => write!(f, "WRITE_TIMEOUT"),
            ErrorCode::TotalTimeout => write!(f, "TOTAL_TIMEOUT"),
            ErrorCode::ConnectionRefused => write!(f, "CONNECTION_REFUSED"),
            ErrorCode::ConnectionReset => write!(f, "CONNECTION_RESET"),
            ErrorCode::ConnectionAborted => write!(f, "CONNECTION_ABORTED"),
            ErrorCode::NotFound => write!(f, "NOT_FOUND"),
            ErrorCode::DnsError => write!(f, "DNS_ERROR"),
            ErrorCode::SslError => write!(f, "SSL_ERROR"),
            ErrorCode::ProxyError => write!(f, "PROXY_ERROR"),
            ErrorCode::InvalidJson => write!(f, "INVALID_JSON"),
            ErrorCode::InvalidXml => write!(f, "INVALID_XML"),
            ErrorCode::InvalidYaml => write!(f, "INVALID_YAML"),
            ErrorCode::MissingField => write!(f, "MISSING_FIELD"),
            ErrorCode::TypeMismatch => write!(f, "TYPE_MISMATCH"),
            ErrorCode::InvalidDataFormat => write!(f, "INVALID_DATA_FORMAT"),
            ErrorCode::RateLimitExceeded => write!(f, "RATE_LIMIT_EXCEEDED"),
            ErrorCode::RateLimitResetSoon => write!(f, "RATE_LIMIT_RESET_SOON"),
            ErrorCode::InternalServerError => write!(f, "INTERNAL_SERVER_ERROR"),
            ErrorCode::ServiceUnavailable => write!(f, "SERVICE_UNAVAILABLE"),
            ErrorCode::GatewayTimeout => write!(f, "GATEWAY_TIMEOUT"),
            ErrorCode::BadGateway => write!(f, "BAD_GATEWAY"),
            ErrorCode::Http2Error => write!(f, "HTTP2_ERROR"),
            ErrorCode::UnknownError => write!(f, "UNKNOWN_ERROR"),
        }
    }
}

/// Extended error information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorInfo {
    /// Error code for programmatic handling
    pub code: String,
    /// Human-readable error message
    pub message: String,
    /// Optional error details (e.g., stack trace, debug info)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// Optional error metadata
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<std::collections::HashMap<String, String>>,
}

impl ErrorInfo {
    /// Create error info from code and message
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
            metadata: None,
        }
    }

    /// Add error details
    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Add error metadata
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata
            .get_or_insert_with(std::collections::HashMap::new)
            .insert(key.into(), value.into());
        self
    }

    /// Add multiple metadata entries
    pub fn with_metadata_map(
        mut self,
        metadata: std::collections::HashMap<String, String>,
    ) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Get the category of this error
    #[must_use]
    pub fn category(&self) -> ErrorCategory {
        match self.code.as_str() {
            "INVALID_API_KEY"
            | "EXPIRED_TOKEN"
            | "INVALID_TOKEN"
            | "INVALID_BASIC_AUTH"
            | "TOKEN_EXPIRED"
            | "TOKEN_REFRESH_FAILED" => ErrorCategory::Auth,
            "CONNECT_TIMEOUT" | "READ_TIMEOUT" | "WRITE_TIMEOUT" | "TOTAL_TIMEOUT" => {
                ErrorCategory::Timeout
            }
            "CONNECTION_REFUSED" | "CONNECTION_RESET" | "CONNECTION_ABORTED" | "NOT_FOUND"
            | "DNS_ERROR" | "SSL_ERROR" | "PROXY_ERROR" => ErrorCategory::Network,
            "INVALID_JSON"
            | "INVALID_XML"
            | "INVALID_YAML"
            | "MISSING_FIELD"
            | "TYPE_MISMATCH"
            | "INVALID_DATA_FORMAT" => ErrorCategory::Parse,
            "RATE_LIMIT_EXCEEDED" | "RATE_LIMIT_RESET_SOON" => ErrorCategory::RateLimit,
            "INTERNAL_SERVER_ERROR"
            | "SERVICE_UNAVAILABLE"
            | "GATEWAY_TIMEOUT"
            | "BAD_GATEWAY"
            | "HTTP2_ERROR" => ErrorCategory::Server,
            _ => ErrorCategory::Unknown,
        }
    }
}

impl fmt::Display for ErrorInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// Unified connector error type
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorError {
    /// Error category
    category: ErrorCategory,
    /// Error code
    code: ErrorCode,
    /// Error info
    info: ErrorInfo,
    /// Whether this is a transient error (值得重试)
    transient: bool,
}

impl ConnectorError {
    /// Create an authentication error
    #[must_use]
    pub fn auth(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Auth,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: false,
        }
    }

    /// Create a timeout error
    #[must_use]
    pub fn timeout(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Timeout,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: true, // Timeouts are often transient
        }
    }

    /// Create a network error
    #[must_use]
    pub fn network(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Network,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: true, // Network errors are often transient
        }
    }

    /// Create a parse error
    #[must_use]
    pub fn parse(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Parse,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: false,
        }
    }

    /// Create a rate limit error
    #[must_use]
    pub fn rate_limit(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::RateLimit,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: true, // Rate limits may reset
        }
    }

    /// Create a server error
    #[must_use]
    pub fn server(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Server,
            code,
            info: ErrorInfo::new(code.to_string(), message),
            transient: true, // Server errors may be transient
        }
    }

    /// Create an unknown error
    #[must_use]
    pub fn unknown(message: impl Into<String>) -> Self {
        Self {
            category: ErrorCategory::Unknown,
            code: ErrorCode::UnknownError,
            info: ErrorInfo::new("UNKNOWN", message),
            transient: false,
        }
    }

    /// Create an IO error wrapper
    #[must_use]
    pub fn from_io_error(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::ConnectionRefused => {
                Self::network(ErrorCode::ConnectionRefused, "Connection refused")
            }
            io::ErrorKind::ConnectionReset => {
                Self::network(ErrorCode::ConnectionReset, "Connection reset")
            }
            io::ErrorKind::ConnectionAborted => {
                Self::network(ErrorCode::ConnectionAborted, "Connection aborted")
            }
            io::ErrorKind::NotFound => Self::network(ErrorCode::NotFound, "Not found"),
            io::ErrorKind::TimedOut => {
                Self::timeout(ErrorCode::TotalTimeout, "Operation timed out")
            }
            _ => Self::unknown(error.to_string()),
        }
    }

    /// Get the error category
    #[must_use]
    pub fn category(&self) -> ErrorCategory {
        self.category
    }

    /// Get the error code
    #[must_use]
    pub fn code(&self) -> &ErrorCode {
        &self.code
    }

    /// Get the error info
    #[must_use]
    pub fn info(&self) -> &ErrorInfo {
        &self.info
    }

    /// Get the error message
    #[must_use]
    pub fn message(&self) -> &str {
        &self.info.message
    }

    /// Get the error code string
    #[must_use]
    pub fn code_str(&self) -> &str {
        &self.info.code
    }

    /// Get error details if available
    #[must_use]
    pub fn details(&self) -> Option<&str> {
        self.info.details.as_deref()
    }

    /// Check if this is a transient error
    #[must_use]
    pub fn is_transient(&self) -> bool {
        self.transient
    }

    /// Check if this is an authentication error
    #[must_use]
    pub fn is_auth_error(&self) -> bool {
        self.category == ErrorCategory::Auth
    }

    /// Check if this is a timeout error
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        self.category == ErrorCategory::Timeout
    }

    /// Check if this is a network error
    #[must_use]
    pub fn is_network_error(&self) -> bool {
        self.category == ErrorCategory::Network
    }

    /// Check if this is a parse error
    #[must_use]
    pub fn is_parse_error(&self) -> bool {
        self.category == ErrorCategory::Parse
    }

    /// Check if this is a rate limit error
    #[must_use]
    pub fn is_rate_limit(&self) -> bool {
        self.category == ErrorCategory::RateLimit
    }

    /// Check if this is a server error
    #[must_use]
    pub fn is_server_error(&self) -> bool {
        self.category == ErrorCategory::Server
    }
}

impl fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.category, self.info)
    }
}

impl std::error::Error for ConnectorError {}

impl From<io::Error> for ConnectorError {
    fn from(error: io::Error) -> Self {
        Self::from_io_error(&error)
    }
}

/// Result type alias for connector operations
pub type ConnectorResult<T> = Result<T, ConnectorError>;

/// Helper to create a connector error result
pub fn err_auth(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::auth(code, message)
}

/// Helper to create a connector timeout error
pub fn err_timeout(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::timeout(code, message)
}

/// Helper to create a connector network error
pub fn err_network(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::network(code, message)
}

/// Helper to create a connector parse error
pub fn err_parse(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::parse(code, message)
}

/// Helper to create a connector rate limit error
pub fn err_rate_limit(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::rate_limit(code, message)
}

/// Helper to create a connector server error
pub fn err_server(code: ErrorCode, message: impl Into<String>) -> ConnectorError {
    ConnectorError::server(code, message)
}

/// Helper to create an unknown connector error
pub fn err_unknown(message: impl Into<String>) -> ConnectorError {
    ConnectorError::unknown(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_error_creation() {
        let err = ConnectorError::auth(ErrorCode::InvalidApiKey, "API key is invalid");

        assert_eq!(err.category(), ErrorCategory::Auth);
        assert_eq!(err.code_str(), "INVALID_API_KEY");
        assert!(!err.is_transient());
        assert!(err.is_auth_error());
    }

    #[test]
    fn timeout_error_creation() {
        let err = ConnectorError::timeout(ErrorCode::ConnectTimeout, "Connection timed out");

        assert_eq!(err.category(), ErrorCategory::Timeout);
        assert!(err.is_transient());
        assert!(err.is_timeout());
    }

    #[test]
    fn network_error_creation() {
        let err = ConnectorError::network(ErrorCode::ConnectionRefused, "Connection refused");

        assert_eq!(err.category(), ErrorCategory::Network);
        assert!(err.is_transient());
        assert!(err.is_network_error());
    }

    #[test]
    fn rate_limit_error_creation() {
        let err = ConnectorError::rate_limit(ErrorCode::RateLimitExceeded, "Too many requests");

        assert_eq!(err.category(), ErrorCategory::RateLimit);
        assert!(err.is_transient());
        assert!(err.is_rate_limit());
    }

    #[test]
    fn io_error_conversion() {
        let io_err = io::Error::new(io::ErrorKind::TimedOut, "timeout");
        let connector_err = ConnectorError::from(io_err);

        assert!(connector_err.is_timeout());
    }

    #[test]
    fn error_info_metadata() {
        let info = ErrorInfo::new("TEST_CODE", "Test message")
            .with_details("Debug details here")
            .with_metadata("request_id", "req-123");

        assert_eq!(info.details, Some("Debug details here".to_string()));
        assert!(info.metadata.is_some());
        assert_eq!(
            info.metadata.as_ref().unwrap().get("request_id"),
            Some(&"req-123".to_string())
        );
    }

    #[test]
    fn error_code_match() {
        assert_eq!(ErrorCode::InvalidApiKey.to_string(), "INVALID_API_KEY");
        assert_eq!(ErrorCode::NotFound.to_string(), "NOT_FOUND");
        assert_eq!(
            ErrorCode::InternalServerError.to_string(),
            "INTERNAL_SERVER_ERROR"
        );
    }

    #[test]
    fn category_from_code() {
        let info = ErrorInfo::new("RATE_LIMIT_EXCEEDED", "Rate limit");
        assert_eq!(info.category(), ErrorCategory::RateLimit);

        let info = ErrorInfo::new("INTERNAL_SERVER_ERROR", "Server error");
        assert_eq!(info.category(), ErrorCategory::Server);

        let info = ErrorInfo::new("SOME_UNKNOWN_CODE", "Unknown");
        assert_eq!(info.category(), ErrorCategory::Unknown);
    }
}
