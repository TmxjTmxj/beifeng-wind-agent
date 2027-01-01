//! Authentication framework for production connectors.
//!
//! Supports:
//! - API Key authentication
//! - Bearer Token authentication
//! - Basic Authentication

use std::fmt;

use base64::{engine::general_purpose, Engine};

/// Authentication method selector
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthMethod {
    ApiKey { key: String, header_name: String },
    BearerToken { token: String },
    Basic { username: String, password: String },
}

impl AuthMethod {
    /// Create API Key authentication with default header name
    #[must_use]
    pub fn api_key(key: impl Into<String>) -> Self {
        Self::ApiKey {
            key: key.into(),
            header_name: "X-API-Key".to_string(),
        }
    }

    /// Create API Key authentication with custom header name
    #[must_use]
    pub fn api_key_with_header(key: impl Into<String>, header_name: impl Into<String>) -> Self {
        Self::ApiKey {
            key: key.into(),
            header_name: header_name.into(),
        }
    }

    /// Create Bearer Token authentication
    #[must_use]
    pub fn bearer_token(token: impl Into<String>) -> Self {
        Self::BearerToken {
            token: token.into(),
        }
    }

    /// Create Basic Authentication
    #[must_use]
    pub fn basic(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self::Basic {
            username: username.into(),
            password: password.into(),
        }
    }

    /// Get the header name for this auth method (if applicable)
    #[must_use]
    pub fn header_name(&self) -> Option<&str> {
        match self {
            AuthMethod::ApiKey { header_name, .. } => Some(header_name),
            AuthMethod::BearerToken { .. } => Some("Authorization"),
            AuthMethod::Basic { .. } => Some("Authorization"),
        }
    }

    /// Get the header value for this auth method
    #[must_use]
    pub fn header_value(&self) -> Option<String> {
        match self {
            AuthMethod::ApiKey { key, header_name } => {
                // For API keys with custom headers, return the key directly
                if header_name.to_ascii_lowercase() != "authorization" {
                    Some(key.clone())
                } else {
                    // For Authorization header with API key, use Bearer style
                    Some(format!("Bearer {}", key))
                }
            }
            AuthMethod::BearerToken { token } => Some(format!("Bearer {}", token)),
            AuthMethod::Basic { username, password } => {
                // Basic auth: base64(username:password)
                let credentials = format!("{}:{}", username, password);
                let encoded = base64_encode(credentials);
                Some(format!("Basic {}", encoded))
            }
        }
    }

    /// Check if this auth method requires a header
    #[must_use]
    pub fn requires_header(&self) -> bool {
        matches!(
            self,
            AuthMethod::ApiKey { .. } | AuthMethod::BearerToken { .. } | AuthMethod::Basic { .. }
        )
    }
}

impl fmt::Display for AuthMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthMethod::ApiKey { header_name, .. } => {
                write!(f, "API Key (header: {})", header_name)
            }
            AuthMethod::BearerToken { .. } => write!(f, "Bearer Token"),
            AuthMethod::Basic { .. } => write!(f, "Basic Auth"),
        }
    }
}

/// Authentication configuration for connectors
#[derive(Debug, Clone, Default)]
pub struct AuthConfig {
    method: Option<AuthMethod>,
    sensitive_headers: Vec<String>,
}

impl AuthConfig {
    /// Create a new empty auth config
    #[must_use]
    pub fn new() -> Self {
        Self {
            method: None,
            sensitive_headers: vec!["authorization".to_string(), "x-api-key".to_string()],
        }
    }

    /// Create auth config with a specific method
    #[must_use]
    pub fn with_method(method: AuthMethod) -> Self {
        Self {
            method: Some(method),
            sensitive_headers: vec!["authorization".to_string(), "x-api-key".to_string()],
        }
    }

    /// Set the authentication method
    pub fn set_method(&mut self, method: AuthMethod) {
        self.method = Some(method);
    }

    /// Get the current authentication method
    #[must_use]
    pub fn method(&self) -> Option<&AuthMethod> {
        self.method.as_ref()
    }

    /// Check if authentication is configured
    #[must_use]
    pub fn is_configured(&self) -> bool {
        self.method.is_some()
    }

    /// Add a header name to the sensitive headers list
    pub fn add_sensitive_header(&mut self, header_name: impl Into<String>) {
        self.sensitive_headers.push(header_name.into());
    }

    /// Get the list of sensitive headers
    #[must_use]
    pub fn sensitive_headers(&self) -> &[String] {
        &self.sensitive_headers
    }

    /// Check if a header should be considered sensitive
    #[must_use]
    pub fn is_sensitive(&self, header_name: &str) -> bool {
        self.sensitive_headers
            .iter()
            .any(|h| h.eq_ignore_ascii_case(header_name))
    }

    /// Apply authentication headers to a request builder
    ///
    /// This is a no-op in this module but intended to be used by HTTP clients
    pub fn apply_headers(&self, headers: &mut crate::infrastructure::http_headers::HeaderMap) {
        if let Some(method) = &self.method {
            if let (Some(name), Some(value)) = (method.header_name(), method.header_value()) {
                headers.insert(name, value);
            }
        }
    }
}

/// Mask sensitive authentication data for logging
#[must_use]
pub fn mask_auth_config(config: &AuthConfig) -> String {
    match config.method() {
        Some(AuthMethod::ApiKey { key, header_name }) => {
            let masked = mask_string(key);
            format!("API Key ({}: {})", header_name, masked)
        }
        Some(AuthMethod::BearerToken { token }) => {
            let masked = mask_string(token);
            format!("Bearer Token ({})", masked)
        }
        Some(AuthMethod::Basic { username, .. }) => {
            format!("Basic Auth (username: {})", username)
        }
        None => "No Authentication".to_string(),
    }
}

/// Mask a string, showing first and last few characters
#[must_use]
pub fn mask_string(value: &str) -> String {
    if value.is_empty() {
        return "[empty]".to_string();
    }
    let len = value.len();
    if len <= 4 {
        "*".repeat(len)
    } else if len <= 8 {
        // For short-medium length, show first 2 and last 2
        format!(
            "{}{}{}",
            &value[..2],
            "*".repeat(len - 4),
            &value[len - 2..]
        )
    } else {
        // For longer strings, show first 5 and last 4, with max 5 asterisks
        let max_asterisks = 5;
        let actual_asterisks = (len - 9).min(max_asterisks);
        format!(
            "{}{}{}",
            &value[..5],
            "*".repeat(actual_asterisks),
            &value[len - 4..]
        )
    }
}

/// Base64 encode with padding (standard)
fn base64_encode(input: String) -> String {
    general_purpose::STANDARD.encode(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_key_auth_headers() {
        let auth = AuthMethod::api_key("my-secret-key-123");
        assert_eq!(auth.header_name(), Some("X-API-Key"));
        assert_eq!(auth.header_value(), Some("my-secret-key-123".to_string()));
    }

    #[test]
    fn api_key_with_custom_header() {
        let auth = AuthMethod::api_key_with_header("key123", "X-Custom-Key");
        assert_eq!(auth.header_name(), Some("X-Custom-Key"));
        assert_eq!(auth.header_value(), Some("key123".to_string()));
    }

    #[test]
    fn bearer_token_auth_headers() {
        let auth = AuthMethod::bearer_token("my-bearer-token");
        assert_eq!(auth.header_name(), Some("Authorization"));
        assert_eq!(
            auth.header_value(),
            Some("Bearer my-bearer-token".to_string())
        );
    }

    #[test]
    fn basic_auth_headers() {
        let auth = AuthMethod::basic("username", "password");
        assert_eq!(auth.header_name(), Some("Authorization"));
        let value = auth.header_value().unwrap();
        assert!(value.starts_with("Basic "));
        // Verify base64 encoding: "username:password" -> "dXNlcm5hbWU6cGFzc3dvcmQ="
        let encoded = value.strip_prefix("Basic ").unwrap();
        assert_eq!(encoded, "dXNlcm5hbWU6cGFzc3dvcmQ=");
    }

    #[test]
    fn mask_string_shows_first_and_last() {
        assert_eq!(mask_string("short"), "sh*rt");
        assert_eq!(mask_string("12345678"), "12****78");
        assert_eq!(mask_string("ab"), "**");
        assert_eq!(mask_string(""), "[empty]");
    }

    #[test]
    fn auth_config_masking() {
        let config = AuthConfig::with_method(AuthMethod::bearer_token("super-secret-token"));
        let masked = mask_auth_config(&config);
        assert!(masked.contains("super*****oken"));
        assert!(!masked.contains("super-secret-token"));
    }

    #[test]
    fn sensitive_headers_filtering() {
        let mut config = AuthConfig::new();
        config.add_sensitive_header("X-Custom-Secret");

        assert!(config.is_sensitive("authorization"));
        assert!(config.is_sensitive("X-API-Key"));
        assert!(config.is_sensitive("x-api-key")); // case insensitive
        assert!(config.is_sensitive("X-Custom-Secret"));
        assert!(!config.is_sensitive("Content-Type"));
    }
}
