//! Health check framework for production connectors.
//!
//! Supports:
//! - Health status: Healthy, Warning, Unhealthy
//! - Latency tracking
//! - Error counting
//! - Last success tracking

use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Health status enum
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    /// Connector is fully operational
    Healthy,
    /// Connector has issues but is partially operational
    Warning,
    /// Connector is not operational
    Unhealthy,
}

impl HealthStatus {
    /// Get the status color for display
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            HealthStatus::Healthy => "healthy",
            HealthStatus::Warning => "warning",
            HealthStatus::Unhealthy => "unhealthy",
        }
    }

    /// Check if the connector is operational
    #[must_use]
    pub fn is_operational(&self) -> bool {
        matches!(self, HealthStatus::Healthy | HealthStatus::Warning)
    }

    /// Check if the connector is fully operational
    #[must_use]
    pub fn is_healthy(&self) -> bool {
        *self == HealthStatus::Healthy
    }
}

impl Default for HealthStatus {
    fn default() -> Self {
        HealthStatus::Unhealthy
    }
}

/// Health check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckResult {
    /// Status of the connector
    pub status: HealthStatus,
    /// Human-readable status message
    pub message: String,
    /// Latency of the last check
    pub latency_ms: f64,
    /// Time of the last successful check
    pub last_success: Option<String>,
    /// Time of the last failure
    pub last_failure: Option<String>,
    /// Total error count since restart
    pub error_count: u64,
    /// Error count in the last check window
    pub consecutive_errors: u64,
    /// Service-specific health data
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl HealthCheckResult {
    /// Create a healthy result
    #[must_use]
    pub fn healthy(message: impl Into<String>) -> Self {
        Self {
            status: HealthStatus::Healthy,
            message: message.into(),
            latency_ms: 0.0,
            last_success: Some(chrono_utc_timestamp()),
            last_failure: None,
            error_count: 0,
            consecutive_errors: 0,
            details: None,
        }
    }

    /// Create a warning result
    #[must_use]
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            status: HealthStatus::Warning,
            message: message.into(),
            latency_ms: 0.0,
            last_success: Some(chrono_utc_timestamp()),
            last_failure: None,
            error_count: 0,
            consecutive_errors: 0,
            details: None,
        }
    }

    /// Create an unhealthy result
    #[must_use]
    pub fn unhealthy(message: impl Into<String>) -> Self {
        Self {
            status: HealthStatus::Unhealthy,
            message: message.into(),
            latency_ms: 0.0,
            last_success: None,
            last_failure: Some(chrono_utc_timestamp()),
            error_count: 1,
            consecutive_errors: 1,
            details: None,
        }
    }

    /// Set the latency
    pub fn with_latency(mut self, latency: Duration) -> Self {
        self.latency_ms = latency.as_millis() as f64;
        self
    }

    /// Increment error count
    pub fn with_error(mut self) -> Self {
        self.error_count += 1;
        self.consecutive_errors += 1;
        self.last_failure = Some(chrono_utc_timestamp());
        self
    }

    /// Reset consecutive error count (on success)
    pub fn success(mut self) -> Self {
        self.consecutive_errors = 0;
        self.last_success = Some(chrono_utc_timestamp());
        self
    }

    /// Set service-specific details
    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}

/// Health check configuration
#[derive(Debug, Clone)]
pub struct HealthConfig {
    /// Maximum latency before warning (default: 2 seconds)
    pub max_latency: Duration,
    /// Maximum error count before unhealthy (default: 5)
    pub max_consecutive_errors: u64,
    /// Health check interval (default: 30 seconds)
    pub check_interval: Duration,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            max_latency: Duration::from_secs(2),
            max_consecutive_errors: 5,
            check_interval: Duration::from_secs(30),
        }
    }
}

impl HealthConfig {
    /// Create a strict health config
    #[must_use]
    pub fn strict() -> Self {
        Self {
            max_latency: Duration::from_secs(1),
            max_consecutive_errors: 3,
            check_interval: Duration::from_secs(10),
        }
    }

    /// Create a permissive health config
    #[must_use]
    pub fn permissive() -> Self {
        Self {
            max_latency: Duration::from_secs(10),
            max_consecutive_errors: 10,
            check_interval: Duration::from_secs(60),
        }
    }
}

/// Health tracker for maintaining state across checks
#[derive(Debug, Clone, Default)]
pub struct HealthTracker {
    /// Current health status
    status: HealthStatus,
    /// Current status message
    message: String,
    /// Latency of the last check
    latency_ms: f64,
    /// Time of the last successful health check
    last_success: Option<Instant>,
    /// Time of the last failed health check
    last_failure: Option<Instant>,
    /// Total error count
    error_count: u64,
    /// Consecutive error count
    consecutive_errors: u64,
}

impl HealthTracker {
    /// Create a new health tracker
    #[must_use]
    pub fn new() -> Self {
        Self {
            status: HealthStatus::Unhealthy,
            message: "Not yet checked".to_string(),
            ..Self::default()
        }
    }

    /// Get the current health status
    #[must_use]
    pub fn status(&self) -> HealthStatus {
        self.status
    }

    /// Get the current message
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Get the current latency in ms
    #[must_use]
    pub fn latency_ms(&self) -> f64 {
        self.latency_ms
    }

    /// Get the current error count
    #[must_use]
    pub fn error_count(&self) -> u64 {
        self.error_count
    }

    /// Get the consecutive error count
    #[must_use]
    pub fn consecutive_errors(&self) -> u64 {
        self.consecutive_errors
    }

    /// Check if the connector is healthy
    #[must_use]
    pub fn is_healthy(&self) -> bool {
        self.status == HealthStatus::Healthy
    }

    /// Check if the connector is unhealthy
    #[must_use]
    pub fn is_unhealthy(&self) -> bool {
        self.status == HealthStatus::Unhealthy
    }

    /// Record a successful health check
    pub fn record_success(&mut self, latency: Duration, message: impl Into<String>) {
        self.status = HealthStatus::Healthy;
        self.message = message.into();
        self.latency_ms = latency.as_millis() as f64;
        self.last_success = Some(Instant::now());
        self.consecutive_errors = 0;
    }

    /// Record a warning health check
    pub fn record_warning(&mut self, latency: Duration, message: impl Into<String>) {
        self.status = HealthStatus::Warning;
        self.message = message.into();
        self.latency_ms = latency.as_millis() as f64;
        self.last_success = Some(Instant::now());
        // Don't reset consecutive errors on warning
    }

    /// Record a failed health check
    pub fn record_failure(&mut self, message: impl Into<String>) {
        self.status = HealthStatus::Unhealthy;
        self.message = message.into();
        self.latency_ms = 0.0;
        self.last_failure = Some(Instant::now());
        self.error_count += 1;
        self.consecutive_errors += 1;
    }

    /// Check if we should mark as unhealthy based on consecutive errors
    #[must_use]
    pub fn should_mark_unhealthy(&self, threshold: u64) -> bool {
        self.consecutive_errors >= threshold
    }

    /// Reset the health tracker
    pub fn reset(&mut self) {
        self.status = HealthStatus::Unhealthy;
        self.message = "Reset".to_string();
        self.latency_ms = 0.0;
        self.last_success = None;
        self.last_failure = None;
        self.error_count = 0;
        self.consecutive_errors = 0;
    }

    /// Build a health check result from current state
    #[must_use]
    pub fn to_result(&self) -> HealthCheckResult {
        HealthCheckResult {
            status: self.status,
            message: self.message.clone(),
            latency_ms: self.latency_ms,
            last_success: self.last_success.map(|t| {
                let duration = t.elapsed();
                let secs = duration.as_secs();
                format!("{}s ago", secs)
            }),
            last_failure: self.last_failure.map(|t| {
                let duration = t.elapsed();
                let secs = duration.as_secs();
                format!("{}s ago", secs)
            }),
            error_count: self.error_count,
            consecutive_errors: self.consecutive_errors,
            details: None,
        }
    }
}

/// Health check handler trait
pub trait HealthCheckHandler: Send + Sync + Debug {
    /// Perform a health check
    fn check_health(&self) -> HealthCheckResult;

    /// Get the connector name
    fn connector_name(&self) -> &str;
}

/// Simple health check implementation
#[derive(Debug)]
pub struct SimpleHealthChecker {
    name: String,
    status: HealthStatus,
    message: String,
}

impl SimpleHealthChecker {
    /// Create a new simple health checker
    #[must_use]
    pub fn new(name: impl Into<String>, status: HealthStatus, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            status,
            message: message.into(),
        }
    }

    /// Create an always-healthy checker
    #[must_use]
    pub fn healthy(name: impl Into<String>) -> Self {
        Self::new(name, HealthStatus::Healthy, "OK")
    }

    /// Create a always-warning checker
    #[must_use]
    pub fn warning(name: impl Into<String>) -> Self {
        Self::new(name, HealthStatus::Warning, "Warning")
    }

    /// Create an always-unhealthy checker
    #[must_use]
    pub fn unhealthy(name: impl Into<String>) -> Self {
        Self::new(name, HealthStatus::Unhealthy, "Unhealthy")
    }
}

impl HealthCheckHandler for SimpleHealthChecker {
    fn check_health(&self) -> HealthCheckResult {
        HealthCheckResult {
            status: self.status,
            message: self.message.clone(),
            latency_ms: 0.1,
            last_success: Some("unknown".to_string()),
            last_failure: None,
            error_count: 0,
            consecutive_errors: 0,
            details: None,
        }
    }

    fn connector_name(&self) -> &str {
        &self.name
    }
}

/// Health check aggregator for multiple connectors
#[derive(Debug, Clone, Default)]
pub struct HealthAggregator {
    checkers: Vec<Arc<dyn HealthCheckHandler>>,
    config: HealthConfig,
}

impl HealthAggregator {
    /// Create a new health aggregator
    #[must_use]
    pub fn new() -> Self {
        Self {
            checkers: Vec::new(),
            config: HealthConfig::default(),
        }
    }

    /// Create with custom config
    #[must_use]
    pub fn with_config(config: HealthConfig) -> Self {
        Self {
            checkers: Vec::new(),
            config,
        }
    }

    /// Register a health checker
    pub fn register(&mut self, checker: impl HealthCheckHandler + 'static) {
        self.checkers.push(Arc::new(checker));
    }

    /// Check all registered connectors and aggregate results
    pub fn check_all(&self) -> Vec<HealthCheckResult> {
        self.checkers
            .iter()
            .map(|c| {
                let start = Instant::now();
                let mut result = c.check_health();
                result.latency_ms = start.elapsed().as_millis() as f64;
                result
            })
            .collect()
    }

    /// Get overall health status
    #[must_use]
    pub fn overall_status(&self) -> HealthStatus {
        let results = self.check_all();

        if results.is_empty() {
            return HealthStatus::Unhealthy;
        }

        // If any is unhealthy, overall is unhealthy
        if results.iter().any(|r| r.status == HealthStatus::Unhealthy) {
            return HealthStatus::Unhealthy;
        }

        // If any is warning, overall is warning
        if results.iter().any(|r| r.status == HealthStatus::Warning) {
            return HealthStatus::Warning;
        }

        HealthStatus::Healthy
    }

    /// Get the config
    #[must_use]
    pub fn config(&self) -> &HealthConfig {
        &self.config
    }
}

/// Timestamp helper
fn chrono_utc_timestamp() -> String {
    // Using a simple timestamp format instead of chrono to avoid dependency
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let secs = now.as_secs();
    let nanos = now.subsec_nanos();
    format!("{}.{:09}Z", secs, nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_status_str() {
        assert_eq!(HealthStatus::Healthy.as_str(), "healthy");
        assert_eq!(HealthStatus::Warning.as_str(), "warning");
        assert_eq!(HealthStatus::Unhealthy.as_str(), "unhealthy");
    }

    #[test]
    fn health_check_result_creation() {
        let result = HealthCheckResult::healthy("All systems operational");

        assert_eq!(result.status, HealthStatus::Healthy);
        assert_eq!(result.message, "All systems operational");
        assert_eq!(result.error_count, 0);
        assert_eq!(result.consecutive_errors, 0);
    }

    #[test]
    fn health_check_with_latency() {
        let result = HealthCheckResult::healthy("OK").with_latency(Duration::from_millis(123));

        assert_eq!(result.status, HealthStatus::Healthy);
        assert!(result.latency_ms >= 100.0);
    }

    #[test]
    fn health_tracker_success() {
        let mut tracker = HealthTracker::new();
        tracker.record_success(Duration::from_millis(50), "OK");

        assert_eq!(tracker.status(), HealthStatus::Healthy);
        assert_eq!(tracker.consecutive_errors(), 0);
    }

    #[test]
    fn health_tracker_failure() {
        let mut tracker = HealthTracker::new();
        tracker.record_failure("Connection refused");

        assert_eq!(tracker.status(), HealthStatus::Unhealthy);
        assert_eq!(tracker.error_count(), 1);
        assert_eq!(tracker.consecutive_errors(), 1);

        // Second failure increments counters
        tracker.record_failure("Connection refused again");
        assert_eq!(tracker.error_count(), 2);
        assert_eq!(tracker.consecutive_errors(), 2);
    }

    #[test]
    fn health_tracker_reset() {
        let mut tracker = HealthTracker::new();
        tracker.record_failure("Error");
        tracker.record_failure("Error");
        tracker.record_failure("Error");

        assert_eq!(tracker.consecutive_errors(), 3);

        tracker.reset();
        assert_eq!(tracker.consecutive_errors(), 0);
        assert_eq!(tracker.status(), HealthStatus::Unhealthy);
    }

    #[test]
    fn health_aggregator() {
        let mut aggregator = HealthAggregator::new();
        aggregator.register(SimpleHealthChecker::healthy("connector1"));
        aggregator.register(SimpleHealthChecker::healthy("connector2"));

        assert_eq!(aggregator.overall_status(), HealthStatus::Healthy);

        let results = aggregator.check_all();
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn health_aggregator_with_unhealthy() {
        let mut aggregator = HealthAggregator::new();
        aggregator.register(SimpleHealthChecker::healthy("connector1"));
        aggregator.register(SimpleHealthChecker::unhealthy("connector2"));

        assert_eq!(aggregator.overall_status(), HealthStatus::Unhealthy);
    }

    #[test]
    fn health_aggregator_with_warning() {
        let mut aggregator = HealthAggregator::new();
        aggregator.register(SimpleHealthChecker::healthy("connector1"));
        aggregator.register(SimpleHealthChecker::warning("connector2"));

        assert_eq!(aggregator.overall_status(), HealthStatus::Warning);
    }

    #[test]
    fn should_mark_unhealthy_threshold() {
        let tracker = HealthTracker::new();
        assert!(!tracker.should_mark_unhealthy(5));

        // Simulate 5 consecutive errors
        #[allow(clippy::iterator_fold_self)]
        let mut mock_tracker = HealthTracker::new();
        for _ in 0..5 {
            mock_tracker.record_failure("error");
        }
        assert!(mock_tracker.should_mark_unhealthy(5));
        assert!(!mock_tracker.should_mark_unhealthy(10));
    }
}
