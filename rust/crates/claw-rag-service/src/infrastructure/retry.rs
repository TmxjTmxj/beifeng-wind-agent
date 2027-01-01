//! Retry and timeout framework for production connectors.
//!
//! Supports:
//! - Request timeout with configurable duration
//! - Maximum retry attempts with exponential backoff
//! - Configurable retry strategies

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Timeout configuration for connector requests
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeoutConfig {
    /// Total request timeout
    pub total: Duration,
    /// Connection timeout
    pub connect: Duration,
    /// Read timeout
    pub read: Duration,
    /// Write timeout
    pub write: Duration,
}

impl Default for TimeoutConfig {
    fn default() -> Self {
        Self {
            total: Duration::from_secs(30),
            connect: Duration::from_secs(10),
            read: Duration::from_secs(20),
            write: Duration::from_secs(20),
        }
    }
}

impl TimeoutConfig {
    /// Create a new timeout config with custom total timeout
    #[must_use]
    pub fn with_total(timeout: Duration) -> Self {
        Self {
            total: timeout,
            ..Self::default()
        }
    }

    /// Create a short timeout for health checks
    #[must_use]
    pub fn short() -> Self {
        Self {
            total: Duration::from_secs(5),
            connect: Duration::from_secs(2),
            read: Duration::from_secs(3),
            write: Duration::from_secs(3),
        }
    }

    /// Create a long timeout for bulk data operations
    #[must_use]
    pub fn long() -> Self {
        Self {
            total: Duration::from_secs(120),
            connect: Duration::from_secs(10),
            read: Duration::from_secs(60),
            write: Duration::from_secs(60),
        }
    }
}

/// Retry strategy configuration
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RetryStrategy {
    /// Fixed number of retries with no backoff
    Fixed { max_attempts: u32 },
    /// Exponential backoff with optional jitter
    Exponential {
        max_attempts: u32,
        base_delay: Duration,
        max_delay: Duration,
        /// Jitter factor (0.0 to 1.0) for randomization
        jitter_factor: f64,
    },
}

impl Default for RetryStrategy {
    fn default() -> Self {
        Self::Exponential {
            max_attempts: 3,
            base_delay: Duration::from_millis(100),
            max_delay: Duration::from_secs(10),
            jitter_factor: 0.1,
        }
    }
}

impl RetryStrategy {
    /// Get the maximum number of attempts (including initial request)
    #[must_use]
    pub fn max_attempts(&self) -> u32 {
        match self {
            RetryStrategy::Fixed { max_attempts } => *max_attempts,
            RetryStrategy::Exponential { max_attempts, .. } => *max_attempts,
        }
    }

    /// Calculate delay before retry attempt (0-indexed)
    #[must_use]
    pub fn calculate_delay(&self, attempt: u32) -> Duration {
        match self {
            RetryStrategy::Fixed { .. } => Duration::ZERO,
            RetryStrategy::Exponential {
                base_delay,
                max_delay,
                jitter_factor,
                ..
            } => {
                if attempt == 0 {
                    return Duration::ZERO;
                }

                // Exponential backoff: base_delay * 2^(attempt-1)
                let exp_delay = *base_delay * (1 << (attempt - 1));

                // Clamp to max delay
                let delay = exp_delay.min(*max_delay);

                // Apply jitter if configured
                if *jitter_factor > 0.0 {
                    // Use a simple deterministic jitter to avoid rand dependency
                    // Simple hash-based jitter using attempt number
                    let base_jitter = ((*jitter_factor * delay.as_millis() as f64) as u64)
                        .saturating_add(attempt as u64);
                    let jitter_ms = base_jitter as i64 % 21 - 10; // range: -10 to +10
                    Duration::from_millis((delay.as_millis() as i64 + jitter_ms).max(0) as u64)
                } else {
                    delay
                }
            }
        }
    }
}

/// Connector timeout and retry configuration
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConnectorRetryConfig {
    /// Global timeout for all requests
    pub timeout: TimeoutConfig,
    /// Retry strategy for failed requests
    pub retry: RetryStrategy,
    /// Whether to retry on network errors
    pub retry_on_network_errors: bool,
    /// Whether to retry on 5xx server errors
    pub retry_on_server_errors: bool,
    /// Whether to retry on rate limit errors
    pub retry_on_rate_limit: bool,
    /// Maximum total time for all retries combined
    pub max_total_retry_time: Option<Duration>,
}

impl Default for ConnectorRetryConfig {
    fn default() -> Self {
        Self {
            timeout: TimeoutConfig::default(),
            retry: RetryStrategy::default(),
            retry_on_network_errors: true,
            retry_on_server_errors: true,
            retry_on_rate_limit: true,
            max_total_retry_time: Some(Duration::from_secs(60)),
        }
    }
}

impl ConnectorRetryConfig {
    /// Create a strict retry config for critical operations
    #[must_use]
    pub fn strict() -> Self {
        Self {
            timeout: TimeoutConfig::with_total(Duration::from_secs(15)),
            retry: RetryStrategy::Exponential {
                max_attempts: 5,
                base_delay: Duration::from_millis(50),
                max_delay: Duration::from_secs(5),
                jitter_factor: 0.2,
            },
            retry_on_network_errors: true,
            retry_on_server_errors: true,
            retry_on_rate_limit: true,
            max_total_retry_time: Some(Duration::from_secs(30)),
        }
    }

    /// Create a permissive retry config for bulk operations
    #[must_use]
    pub fn permissive() -> Self {
        Self {
            timeout: TimeoutConfig::long(),
            retry: RetryStrategy::Exponential {
                max_attempts: 3,
                base_delay: Duration::from_millis(200),
                max_delay: Duration::from_secs(30),
                jitter_factor: 0.3,
            },
            retry_on_network_errors: true,
            retry_on_server_errors: true,
            retry_on_rate_limit: false, // Don't retry rate limits automatically
            max_total_retry_time: Some(Duration::from_secs(120)),
        }
    }
}

/// Retry state for tracking attempts
#[derive(Clone)]
pub struct RetryState {
    /// Current attempt number (0 = initial request)
    attempt: u32,
    /// Total elapsed time
    elapsed: Duration,
    /// Last error encountered
    last_error: Option<String>,
    /// Retry configuration for this state
    config: Option<ConnectorRetryConfig>,
}

impl RetryState {
    /// Create a new retry state
    #[must_use]
    pub fn new() -> Self {
        Self {
            attempt: 0,
            elapsed: Duration::ZERO,
            last_error: None,
            config: None,
        }
    }

    /// Create a retry state with initial attempt
    #[must_use]
    pub fn with_attempt(attempt: u32) -> Self {
        Self {
            attempt,
            elapsed: Duration::ZERO,
            last_error: None,
            config: None,
        }
    }

    /// Create a retry state with configuration
    #[must_use]
    pub fn with_config(config: ConnectorRetryConfig) -> Self {
        Self {
            attempt: 0,
            elapsed: Duration::ZERO,
            last_error: None,
            config: Some(config),
        }
    }

    /// Create a retry state with initial attempt and configuration
    #[must_use]
    pub fn with_attempt_and_config(config: ConnectorRetryConfig, attempt: u32) -> Self {
        Self {
            attempt,
            elapsed: Duration::ZERO,
            last_error: None,
            config: Some(config),
        }
    }

    /// Set the retry configuration
    pub fn set_config(&mut self, config: ConnectorRetryConfig) {
        self.config = Some(config);
    }

    /// Increment the attempt counter
    pub fn next_attempt(&mut self, error: Option<String>) {
        self.attempt += 1;
        if let Some(err) = error {
            self.last_error = Some(err);
        }
    }

    /// Update elapsed time
    pub fn record_duration(&mut self, duration: Duration) {
        self.elapsed += duration;
    }

    /// Get the current attempt number
    #[must_use]
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Get the total elapsed time
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Get the last error (if any)
    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Get the retry configuration (if set)
    #[must_use]
    pub fn config(&self) -> Option<&ConnectorRetryConfig> {
        self.config.as_ref()
    }

    /// Check if we can retry given the configuration
    #[must_use]
    pub fn can_retry(&self) -> bool {
        if let Some(config) = &self.config {
            let max_attempts = config.retry.max_attempts();
            let remaining_attempts = max_attempts.saturating_sub(self.attempt);

            if remaining_attempts == 0 {
                return false;
            }

            // Check total retry time limit
            if let Some(max_total) = config.max_total_retry_time {
                if self.elapsed + config.retry.calculate_delay(self.attempt) > max_total {
                    return false;
                }
            }

            true
        } else {
            // If no config is set, allow unlimited retries (default behavior)
            true
        }
    }
}

/// A guard that tracks request duration for retry purposes
pub struct RetryTimer {
    start: Instant,
    state: RetryState,
}

impl RetryTimer {
    /// Create a new retry timer
    #[must_use]
    pub fn new(config: ConnectorRetryConfig) -> Self {
        Self {
            start: Instant::now(),
            state: RetryState::with_config(config),
        }
    }

    /// Create with an initial attempt counter
    #[must_use]
    pub fn with_attempt(config: ConnectorRetryConfig, attempt: u32) -> Self {
        Self {
            start: Instant::now(),
            state: RetryState::with_attempt_and_config(config, attempt),
        }
    }

    /// Create with config
    #[must_use]
    pub fn with_config(config: ConnectorRetryConfig) -> Self {
        Self {
            start: Instant::now(),
            state: RetryState::with_config(config),
        }
    }

    /// Get the current retry state
    #[must_use]
    pub fn state(&self) -> &RetryState {
        &self.state
    }

    /// Get mutable access to the retry state
    #[must_use]
    pub fn state_mut(&mut self) -> &mut RetryState {
        &mut self.state
    }

    /// Check if we can retry
    #[must_use]
    pub fn can_retry(&self) -> bool {
        self.state.can_retry()
    }

    /// Calculate delay before next retry
    #[must_use]
    pub fn next_delay(&self) -> Duration {
        if let Some(config) = self.state.config() {
            config.retry.calculate_delay(self.state.attempt)
        } else {
            Duration::ZERO
        }
    }

    /// Record a completed request attempt
    pub fn finished_attempt(&mut self, error: Option<String>) {
        self.state.record_duration(self.start.elapsed());
        self.state.next_attempt(error);
        self.start = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_timeout_config() {
        let config = TimeoutConfig::default();
        assert_eq!(config.total.as_secs(), 30);
        assert_eq!(config.connect.as_secs(), 10);
    }

    #[test]
    fn short_timeout() {
        let config = TimeoutConfig::short();
        assert_eq!(config.total.as_secs(), 5);
    }

    #[test]
    fn long_timeout() {
        let config = TimeoutConfig::long();
        assert_eq!(config.total.as_secs(), 120);
    }

    #[test]
    fn default_retry_strategy() {
        let strategy = RetryStrategy::default();
        assert_eq!(strategy.max_attempts(), 3);
    }

    #[test]
    fn exponential_backoff_delays() {
        let strategy = RetryStrategy::Exponential {
            max_attempts: 5,
            base_delay: Duration::from_millis(100),
            max_delay: Duration::from_secs(10),
            jitter_factor: 0.0, // No jitter for deterministic test
        };

        // Attempt 0: no delay (this is the initial request)
        assert_eq!(strategy.calculate_delay(0), Duration::ZERO);

        // Attempt 1: 100ms
        assert_eq!(strategy.calculate_delay(1), Duration::from_millis(100));

        // Attempt 2: 200ms
        assert_eq!(strategy.calculate_delay(2), Duration::from_millis(200));

        // Attempt 3: 400ms
        assert_eq!(strategy.calculate_delay(3), Duration::from_millis(400));

        // Attempt 4: 800ms
        assert_eq!(strategy.calculate_delay(4), Duration::from_millis(800));

        // Attempt 5: 1600ms, but capped at 10s
        assert_eq!(strategy.calculate_delay(5), Duration::from_millis(1600));
    }

    #[test]
    fn retry_state_can_retry() {
        let config = ConnectorRetryConfig::default();
        let mut state = RetryState::with_config(config.clone());

        // Should be able to retry initially
        assert!(state.can_retry());

        // After max attempts, cannot retry
        for _ in 0..config.retry.max_attempts() {
            state.next_attempt(None);
        }
        assert!(!state.can_retry());
    }

    #[test]
    fn retry_timer_tracks_attempts() {
        let config = ConnectorRetryConfig::default();
        let mut timer = RetryTimer::new(config);

        assert_eq!(timer.state().attempt(), 0);
        assert!(timer.can_retry());

        timer.finished_attempt(Some("network error".to_string()));
        assert_eq!(timer.state().attempt(), 1);
        assert_eq!(timer.state().last_error(), Some("network error"));

        timer.finished_attempt(None);
        assert_eq!(timer.state().attempt(), 2);
    }
}
