//! HTTP headers utilities for production connectors.
//!
//! Provides types and utilities for working with HTTP headers.

use std::collections::HashMap;

/// Simple header map for connector use
#[derive(Debug, Clone, Default)]
pub struct HeaderMap {
    headers: HashMap<String, String>,
}

impl HeaderMap {
    /// Create a new empty header map
    pub fn new() -> Self {
        Self {
            headers: HashMap::new(),
        }
    }

    /// Insert a header value
    pub fn insert(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.insert(name.into(), value.into());
    }

    /// Get a header value
    pub fn get(&self, name: impl AsRef<str>) -> Option<&str> {
        self.headers.get(name.as_ref()).map(|s| s.as_str())
    }

    /// Remove a header
    pub fn remove(&mut self, name: impl AsRef<str>) -> Option<String> {
        self.headers.remove(name.as_ref())
    }

    /// Check if a header exists
    pub fn contains(&self, name: impl AsRef<str>) -> bool {
        self.headers.contains_key(name.as_ref())
    }

    /// Get all headers
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.headers.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    /// Get the number of headers
    pub fn len(&self) -> usize {
        self.headers.len()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }

    /// Clear all headers
    pub fn clear(&mut self) {
        self.headers.clear();
    }

    /// Merge another header map
    pub fn extend(&mut self, other: &HeaderMap) {
        self.headers
            .extend(other.headers.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
}

/// Common header names as constants
pub mod headers {
    /// Authorization header
    pub const AUTHORIZATION: &str = "Authorization";
    /// Content-Type header
    pub const CONTENT_TYPE: &str = "Content-Type";
    /// Accept header
    pub const ACCEPT: &str = "Accept";
    /// X-Request-ID header
    pub const X_REQUEST_ID: &str = "X-Request-ID";
    /// X-API-Key header
    pub const X_API_KEY: &str = "X-API-Key";
    /// Content-Length header
    pub const CONTENT_LENGTH: &str = "Content-Length";
    /// Cache-Control header
    pub const CACHE_CONTROL: &str = "Cache-Control";
    /// User-Agent header
    pub const USER_AGENT: &str = "User-Agent";
    /// Retry-After header (for rate limiting)
    pub const RETRY_AFTER: &str = "Retry-After";
    /// Link header (for pagination)
    pub const LINK: &str = "Link";
}

/// Build an Authorization header value
pub fn build_auth_header(method: &str, credentials: &str) -> String {
    format!("{} {}", method, credentials)
}

/// Create a Bearer token header
pub fn bearer_token(token: impl Into<String>) -> String {
    format!("Bearer {}", token.into())
}

/// Create a Basic auth header
pub fn basic_auth(username: impl Into<String>, password: impl Into<String>) -> String {
    let credentials = format!("{}:{}", username.into(), password.into());
    format!("Basic {}", base64_encode(credentials))
}

/// Base64 encode with padding (standard)
fn base64_encode(input: String) -> String {
    use base64::{engine::general_purpose, Engine};
    general_purpose::STANDARD.encode(input)
}

/// Extract cursor from Link header (RFC 5988)
pub fn extract_cursor_from_link(link: &str, rel: &str) -> Option<String> {
    // Parse Link: <url>; rel="next", <url>; rel="prev"
    link.split(',').map(|s| s.trim()).find_map(|part| {
        let part = part.trim();
        if !part.contains(&format!("rel=\"{}\"", rel)) {
            return None;
        }

        // Extract URL from <url>
        let url_start = part.find('<')?;
        let url_end = part.find('>')?;

        let url = &part[url_start + 1..url_end];

        // Extract cursor from URL query parameters
        extract_query_param(url, "cursor")
    })
}

/// Extract a query parameter from a URL
pub fn extract_query_param(url: &str, param: &str) -> Option<String> {
    let query_start = url.find('?')?;
    let query = &url[query_start + 1..];

    query.split('&').find_map(|pair| {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next()?;
        let value = parts.next()?;

        if key == param {
            Some(value.to_string())
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_map_operations() {
        let mut headers = HeaderMap::new();
        headers.insert("Content-Type", "application/json");
        headers.insert("X-Custom", "value");

        assert_eq!(headers.get("Content-Type"), Some("application/json"));
        assert_eq!(headers.get("X-Custom"), Some("value"));
        assert_eq!(headers.get("Missing"), None);

        headers.remove("X-Custom");
        assert_eq!(headers.get("X-Custom"), None);
    }

    #[test]
    fn test_build_auth_header() {
        let header = build_auth_header("Bearer", "token123");
        assert_eq!(header, "Bearer token123");
    }

    #[test]
    fn basic_auth_header() {
        let header = basic_auth("user", "pass");
        // "user:pass" base64 encoded
        assert!(header.starts_with("Basic "));
        let encoded = header.strip_prefix("Basic ").unwrap();
        assert_eq!(encoded, "dXNlcjpwYXNz");
    }

    #[test]
    fn extract_cursor_from_link_header() {
        let link = r#"<https://api.example.com/data?cursor=abc123>; rel="next""#;
        let cursor = extract_cursor_from_link(link, "next");
        assert_eq!(cursor, Some("abc123".to_string()));
    }

    #[test]
    fn test_extract_query_param() {
        let url = "https://api.example.com/data?cursor=abc123&limit=50";
        assert_eq!(
            extract_query_param(url, "cursor"),
            Some("abc123".to_string())
        );
        assert_eq!(extract_query_param(url, "limit"), Some("50".to_string()));
        assert_eq!(extract_query_param(url, "missing"), None);
    }
}
