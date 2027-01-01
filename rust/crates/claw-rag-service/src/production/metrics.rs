//! Connector metrics and statistics tracking for production.
//!
//! Statistics:
//! - 请求总数 (Total requests)
//! - 成功率 (Success rate)
//! - 失败率 (Failure rate)
//! - 平均耗时 (Average latency)
//! - 最近失败原因 (Recent failure reasons)

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Connector metrics for a single connector instance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorMetrics {
    /// Connector name
    pub connector: String,
    /// Total requests
    pub total_requests: u64,
    /// Successful requests
    pub success_count: u64,
    /// Failed requests
    pub failure_count: u64,
    ///请求总数 (Total duration for average calculation)
    pub total_duration_ms: f64,
    /// Average latency in milliseconds
    pub avg_latency_ms: f64,
    /// Minimum latency recorded
    pub min_latency_ms: Option<f64>,
    /// Maximum latency recorded
    pub max_latency_ms: Option<f64>,
    /// Success rate (0.0 to 1.0)
    pub success_rate: f64,
    /// Failure rate (0.0 to 1.0)
    pub failure_rate: f64,
    /// Last success timestamp
    pub last_success: Option<String>,
    /// Last failure timestamp
    pub last_failure: Option<String>,
    /// Recent failure reasons (last N failures)
    pub recent_failures: Vec<FailureReason>,
    /// Number of retries performed
    pub total_retries: u64,
    ///Number of timeouts
    pub timeout_count: u64,
}

impl ConnectorMetrics {
    /// Create new metrics for a connector
    #[must_use]
    pub fn new(connector: impl Into<String>) -> Self {
        Self {
            connector: connector.into(),
            total_requests: 0,
            success_count: 0,
            failure_count: 0,
            total_duration_ms: 0.0,
            avg_latency_ms: 0.0,
            min_latency_ms: None,
            max_latency_ms: None,
            success_rate: 0.0,
            failure_rate: 0.0,
            last_success: None,
            last_failure: None,
            recent_failures: Vec::new(),
            total_retries: 0,
            timeout_count: 0,
        }
    }

    /// Record a successful request
    pub fn record_success(&mut self, latency: Duration) {
        self.total_requests += 1;
        self.success_count += 1;

        let latency_ms = latency.as_millis() as f64;
        self.total_duration_ms += latency_ms;

        // Update average
        self.avg_latency_ms = self.total_duration_ms / self.total_requests as f64;

        // Update min/max
        self.min_latency_ms = Some(
            self.min_latency_ms
                .map_or(latency_ms, |min| min.min(latency_ms)),
        );
        self.max_latency_ms = Some(
            self.max_latency_ms
                .map_or(latency_ms, |max| max.max(latency_ms)),
        );

        // Update rates
        self.success_rate = self.success_count as f64 / self.total_requests as f64;
        self.failure_rate = self.failure_count as f64 / self.total_requests as f64;

        self.last_success = Some(chrono_utc_timestamp());
    }

    /// Record a failed request
    pub fn record_failure(&mut self, reason: FailureReason, latency: Duration) {
        self.total_requests += 1;
        self.failure_count += 1;

        let latency_ms = latency.as_millis() as f64;
        self.total_duration_ms += latency_ms;

        // Update average
        self.avg_latency_ms = self.total_duration_ms / self.total_requests as f64;

        // Update min/max
        self.min_latency_ms = Some(
            self.min_latency_ms
                .map_or(latency_ms, |min| min.min(latency_ms)),
        );
        self.max_latency_ms = Some(
            self.max_latency_ms
                .map_or(latency_ms, |max| max.max(latency_ms)),
        );

        // Update rates
        self.success_rate = self.success_count as f64 / self.total_requests as f64;
        self.failure_rate = self.failure_count as f64 / self.total_requests as f64;

        self.last_failure = Some(chrono_utc_timestamp());

        // Add to recent failures (keep last 10)
        self.recent_failures.push(reason);
        if self.recent_failures.len() > 10 {
            self.recent_failures
                .drain(0..(self.recent_failures.len() - 10));
        }
    }

    /// Record a retry
    pub fn record_retry(&mut self) {
        self.total_retries += 1;
    }

    /// Record a timeout
    pub fn record_timeout(&mut self) {
        self.timeout_count += 1;
    }

    /// Get the total number of attempts (including retries)
    #[must_use]
    pub fn total_attempts(&self) -> u64 {
        self.total_requests + self.total_retries
    }
}

/// Failure reason for metrics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FailureReason {
    /// Error code
    pub error_code: String,
    /// Error message
    pub message: String,
    /// Timestamp of failure
    pub timestamp: String,
    /// Whether this was a timeout
    pub is_timeout: bool,
    /// Whether this was a network error
    pub is_network_error: bool,
    /// Whether this was a rate limit
    pub is_rate_limit: bool,
}

impl FailureReason {
    /// Create a new failure reason
    #[must_use]
    pub fn new(error_code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error_code: error_code.into(),
            message: message.into(),
            timestamp: chrono_utc_timestamp(),
            is_timeout: false,
            is_network_error: false,
            is_rate_limit: false,
        }
    }

    /// Create a timeout failure reason
    #[must_use]
    pub fn timeout(message: impl Into<String>) -> Self {
        Self {
            error_code: "TIMEOUT".to_string(),
            message: message.into(),
            timestamp: chrono_utc_timestamp(),
            is_timeout: true,
            is_network_error: false,
            is_rate_limit: false,
        }
    }

    /// Create a network failure reason
    #[must_use]
    pub fn network(message: impl Into<String>) -> Self {
        Self {
            error_code: "NETWORK".to_string(),
            message: message.into(),
            timestamp: chrono_utc_timestamp(),
            is_timeout: false,
            is_network_error: true,
            is_rate_limit: false,
        }
    }

    /// Create a rate limit failure reason
    #[must_use]
    pub fn rate_limit(message: impl Into<String>) -> Self {
        Self {
            error_code: "RATE_LIMIT".to_string(),
            message: message.into(),
            timestamp: chrono_utc_timestamp(),
            is_timeout: false,
            is_network_error: false,
            is_rate_limit: true,
        }
    }
}

/// Metrics collector for managing multiple connectors
#[derive(Debug, Clone, Default)]
pub struct MetricsCollector {
    metrics: Vec<ConnectorMetrics>,
}

impl MetricsCollector {
    /// Create a new metrics collector
    #[must_use]
    pub fn new() -> Self {
        Self {
            metrics: Vec::new(),
        }
    }

    /// Get or create metrics for a connector
    pub fn get_or_create(&mut self, connector: impl Into<String>) -> &mut ConnectorMetrics {
        let name = connector.into();
        // Check if it exists without borrow conflict
        if let Some(idx) = self.metrics.iter().position(|m| m.connector == name) {
            &mut self.metrics[idx]
        } else {
            self.metrics.push(ConnectorMetrics::new(name.clone()));
            self.metrics.last_mut().unwrap()
        }
    }

    /// Record a success for a connector
    pub fn record_success(&mut self, connector: impl Into<String>, latency: Duration) {
        self.get_or_create(connector).record_success(latency);
    }

    /// Record a failure for a connector
    pub fn record_failure(
        &mut self,
        connector: impl Into<String>,
        reason: FailureReason,
        latency: Duration,
    ) {
        self.get_or_create(connector)
            .record_failure(reason, latency);
    }

    /// Record a retry for a connector
    pub fn record_retry(&mut self, connector: impl Into<String>) {
        self.get_or_create(connector).record_retry();
    }

    /// Record a timeout for a connector
    pub fn record_timeout(&mut self, connector: impl Into<String>) {
        self.get_or_create(connector).record_timeout();
    }

    /// Get metrics for a specific connector
    #[must_use]
    pub fn get(&self, connector: &str) -> Option<&ConnectorMetrics> {
        self.metrics.iter().find(|m| m.connector == connector)
    }

    /// Get all metrics
    #[must_use]
    pub fn all(&self) -> &[ConnectorMetrics] {
        &self.metrics
    }

    ///Get connector names
    #[must_use]
    pub fn connector_names(&self) -> Vec<&str> {
        self.metrics.iter().map(|m| m.connector.as_str()).collect()
    }

    /// Reset all metrics
    pub fn reset_all(&mut self) {
        for m in &mut self.metrics {
            *m = ConnectorMetrics::new(m.connector.clone());
        }
    }

    /// Get overall health metrics
    #[must_use]
    pub fn overall_health(&self) -> OverallHealth {
        if self.metrics.is_empty() {
            return OverallHealth::Unknown;
        }

        let total_success: u64 = self.metrics.iter().map(|m| m.success_count).sum();
        let total_failure: u64 = self.metrics.iter().map(|m| m.failure_count).sum();

        let total = total_success + total_failure;
        if total == 0 {
            return OverallHealth::Unknown;
        }

        let success_rate = total_success as f64 / total as f64;

        if success_rate >= 0.99 {
            OverallHealth::Excellent
        } else if success_rate >= 0.95 {
            OverallHealth::Good
        } else if success_rate >= 0.90 {
            OverallHealth::Fair
        } else if success_rate >= 0.80 {
            OverallHealth::Poor
        } else {
            OverallHealth::Critical
        }
    }
}

/// Overall system health based on metrics
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverallHealth {
    /// Unknown health (no data)
    Unknown,
    /// 99%+ success rate
    Excellent,
    /// 95-99% success rate
    Good,
    /// 90-95% success rate
    Fair,
    /// 80-90% success rate
    Poor,
    /// <80% success rate
    Critical,
}

impl OverallHealth {
    /// Get the health status string
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            OverallHealth::Unknown => "unknown",
            OverallHealth::Excellent => "excellent",
            OverallHealth::Good => "good",
            OverallHealth::Fair => "fair",
            OverallHealth::Poor => "poor",
            OverallHealth::Critical => "critical",
        }
    }

    /// Get the numeric success rate threshold
    #[must_use]
    pub fn threshold(&self) -> f64 {
        match self {
            OverallHealth::Unknown => 0.0,
            OverallHealth::Excellent => 0.99,
            OverallHealth::Good => 0.95,
            OverallHealth::Fair => 0.90,
            OverallHealth::Poor => 0.80,
            OverallHealth::Critical => 0.0,
        }
    }
}

/// In-memory metrics store with thread-safe access
#[derive(Debug, Clone, Default)]
pub struct SharedMetrics(Arc<Mutex<MetricsCollector>>);

impl SharedMetrics {
    /// Create a new shared metrics store
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(MetricsCollector::new())))
    }

    /// Record a success
    pub fn record_success(&self, connector: impl Into<String>, latency: Duration) {
        if let Ok(mut metrics) = self.0.lock() {
            metrics.record_success(connector, latency);
        }
    }

    /// Record a failure
    pub fn record_failure(
        &self,
        connector: impl Into<String>,
        reason: FailureReason,
        latency: Duration,
    ) {
        if let Ok(mut metrics) = self.0.lock() {
            metrics.record_failure(connector, reason, latency);
        }
    }

    /// Record a retry
    pub fn record_retry(&self, connector: impl Into<String>) {
        if let Ok(mut metrics) = self.0.lock() {
            metrics.record_retry(connector);
        }
    }

    /// Record a timeout
    pub fn record_timeout(&self, connector: impl Into<String>) {
        if let Ok(mut metrics) = self.0.lock() {
            metrics.record_timeout(connector);
        }
    }

    /// Get all metrics
    #[must_use]
    pub fn all(&self) -> Vec<ConnectorMetrics> {
        if let Ok(metrics) = self.0.lock() {
            metrics.all().to_vec()
        } else {
            Vec::new()
        }
    }

    /// Get metrics for a connector
    #[must_use]
    pub fn get(&self, connector: &str) -> Option<ConnectorMetrics> {
        if let Ok(metrics) = self.0.lock() {
            metrics.get(connector).cloned()
        } else {
            None
        }
    }
}

/// Simple metrics recorder (no sync, for single-threaded use)
#[derive(Debug, Clone, Default)]
pub struct SimpleMetrics {
    connector: String,
    total_requests: u64,
    success_count: u64,
    failure_count: u64,
    total_duration_ms: f64,
    recent_latencies: VecDeque<f64>,
    recent_failures: VecDeque<FailureReason>,
}

impl SimpleMetrics {
    /// Create new simple metrics
    #[must_use]
    pub fn new(connector: impl Into<String>) -> Self {
        Self {
            connector: connector.into(),
            ..Self::default()
        }
    }

    /// Get connector name for this metrics stream
    #[must_use]
    pub fn connector(&self) -> &str {
        &self.connector
    }

    /// Record a success
    pub fn record_success(&mut self, latency: Duration) {
        self.total_requests += 1;
        self.success_count += 1;

        let latency_ms = latency.as_millis() as f64;
        self.total_duration_ms += latency_ms;

        // Keep last 100 latencies for rolling average
        self.recent_latencies.push_back(latency_ms);
        if self.recent_latencies.len() > 100 {
            self.recent_latencies.pop_front();
        }
    }

    /// Record a failure
    pub fn record_failure(&mut self, reason: FailureReason, latency: Duration) {
        self.total_requests += 1;
        self.failure_count += 1;

        let latency_ms = latency.as_millis() as f64;
        self.total_duration_ms += latency_ms;

        self.recent_latencies.push_back(latency_ms);
        if self.recent_latencies.len() > 100 {
            self.recent_latencies.pop_front();
        }

        self.recent_failures.push_back(reason);
        if self.recent_failures.len() > 20 {
            self.recent_failures.pop_front();
        }
    }

    /// Get the rolling average latency (last 100 requests)
    #[must_use]
    pub fn rolling_avg_latency(&self) -> f64 {
        if self.recent_latencies.is_empty() {
            return 0.0;
        }
        self.recent_latencies.iter().sum::<f64>() / self.recent_latencies.len() as f64
    }

    /// Get the total average latency
    #[must_use]
    pub fn avg_latency(&self) -> f64 {
        if self.total_requests == 0 {
            return 0.0;
        }
        self.total_duration_ms / self.total_requests as f64
    }

    /// Get success rate
    #[must_use]
    pub fn success_rate(&self) -> f64 {
        if self.total_requests == 0 {
            return 1.0;
        }
        self.success_count as f64 / self.total_requests as f64
    }

    /// Get failure rate
    #[must_use]
    pub fn failure_rate(&self) -> f64 {
        if self.total_requests == 0 {
            return 0.0;
        }
        self.failure_count as f64 / self.total_requests as f64
    }

    /// Get recent failures
    #[must_use]
    pub fn recent_failures(&self) -> &[FailureReason] {
        self.recent_failures.as_slices().0
    }
}

/// Duration tracker for closures
pub struct DurationTracker {
    start: Instant,
    metrics: Option<std::sync::Arc<std::sync::Mutex<SimpleMetrics>>>,
    connector: Option<String>,
}

impl DurationTracker {
    /// Create a new duration tracker
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            metrics: None,
            connector: None,
        }
    }

    /// Create with metrics tracking
    #[must_use]
    pub fn with_metrics(
        metrics: std::sync::Arc<std::sync::Mutex<SimpleMetrics>>,
        connector: impl Into<String>,
    ) -> Self {
        Self {
            start: Instant::now(),
            metrics: Some(metrics),
            connector: Some(connector.into()),
        }
    }

    /// Get elapsed time since start
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Stop tracking and record duration
    pub fn stop(self, success: bool, latency: Duration, reason: Option<FailureReason>) {
        let _connector_name = self.connector.as_deref();
        if let Some(metrics) = &self.metrics {
            if let Ok(mut m) = metrics.lock() {
                if success {
                    m.record_success(latency);
                } else if let Some(reason) = reason {
                    m.record_failure(reason, latency);
                }
            }
        }
    }
}

/// Timestamp helper
fn chrono_utc_timestamp() -> String {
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
    fn connector_metrics_creation() {
        let metrics = ConnectorMetrics::new("scada");

        assert_eq!(metrics.connector, "scada");
        assert_eq!(metrics.total_requests, 0);
        assert_eq!(metrics.success_count, 0);
        assert_eq!(metrics.success_rate, 0.0);
    }

    #[test]
    fn record_success_updates_stats() {
        let mut metrics = ConnectorMetrics::new("scada");

        metrics.record_success(Duration::from_millis(100));

        assert_eq!(metrics.total_requests, 1);
        assert_eq!(metrics.success_count, 1);
        assert_eq!(metrics.success_rate, 1.0);
        assert_eq!(metrics.failure_rate, 0.0);
        assert_eq!(metrics.avg_latency_ms, 100.0);
    }

    #[test]
    fn record_failure_updates_stats() {
        let mut metrics = ConnectorMetrics::new("scada");

        metrics.record_failure(
            FailureReason::new("TIMEOUT", "Request timed out"),
            Duration::from_millis(5000),
        );

        assert_eq!(metrics.total_requests, 1);
        assert_eq!(metrics.failure_count, 1);
        assert_eq!(metrics.failure_rate, 1.0);
        assert_eq!(metrics.avg_latency_ms, 5000.0);
    }

    #[test]
    fn multiple_records_update_averages() {
        let mut metrics = ConnectorMetrics::new("scada");

        metrics.record_success(Duration::from_millis(100));
        metrics.record_success(Duration::from_millis(200));
        metrics.record_failure(
            FailureReason::new("ERROR", "Error"),
            Duration::from_millis(1000),
        );

        assert_eq!(metrics.total_requests, 3);
        assert_eq!(metrics.success_count, 2);
        assert_eq!(metrics.failure_count, 1);
        assert!((metrics.avg_latency_ms - 433.33).abs() < 0.01);
    }

    #[test]
    fn recent_failures_capped_at_10() {
        let mut metrics = ConnectorMetrics::new("scada");

        for i in 0..15 {
            metrics.record_failure(
                FailureReason::new("ERROR", format!("Error {}", i)),
                Duration::ZERO,
            );
        }

        assert_eq!(metrics.recent_failures.len(), 10);
        // First failure should be gone
        assert!(!metrics.recent_failures[0].message.contains("Error 0"));
    }

    #[test]
    fn metrics_collector() {
        let mut collector = MetricsCollector::new();

        collector.record_success("scada", Duration::from_millis(100));
        collector.record_success("scada", Duration::from_millis(200));
        collector.record_failure("cmms", FailureReason::new("ERROR", "Error"), Duration::ZERO);

        let scada = collector.get("scada").unwrap();
        assert_eq!(scada.total_requests, 2);

        let cmms = collector.get("cmms").unwrap();
        assert_eq!(cmms.total_requests, 1);
    }

    #[test]
    fn overall_health() {
        let mut collector = MetricsCollector::new();

        // 10 successes, 0 failures = 100% = Excellent
        for _ in 0..10 {
            collector.record_success("scada", Duration::ZERO);
        }
        assert_eq!(collector.overall_health(), OverallHealth::Excellent);

        // Add failures to test other levels
        for _ in 0..1 {
            collector.record_failure(
                "scada",
                FailureReason::new("ERROR", "Error"),
                Duration::ZERO,
            );
        }
        assert_eq!(collector.overall_health(), OverallHealth::Fair); // 91% falls in Fair range

        for _ in 0..5 {
            collector.record_failure(
                "scada",
                FailureReason::new("ERROR", "Error"),
                Duration::ZERO,
            );
        }
        assert_eq!(collector.overall_health(), OverallHealth::Critical); // 62.5%
    }

    #[test]
    fn simple_metrics() {
        let mut metrics = SimpleMetrics::new("scada");

        metrics.record_success(Duration::from_millis(100));
        metrics.record_success(Duration::from_millis(200));
        metrics.record_failure(
            FailureReason::new("ERROR", "Error"),
            Duration::from_millis(500),
        );

        assert_eq!(metrics.total_requests, 3);
        assert_eq!(metrics.success_count, 2);
        assert_eq!(metrics.failure_count, 1);
        assert!((metrics.rolling_avg_latency() - 266.67).abs() < 0.01);
        assert!((metrics.success_rate() - 0.667).abs() < 0.01);
    }

    #[test]
    fn shared_metrics() {
        let metrics = SharedMetrics::new();

        metrics.record_success("scada", Duration::from_millis(100));

        let all = metrics.all();
        assert!(!all.is_empty());
        assert_eq!(all[0].connector, "scada");
    }
}
