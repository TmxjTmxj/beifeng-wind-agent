//! Timeout handling for production connectors.
//!
//! Provides configurable timeout strategies and duration tracking.

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Timeout error type
#[derive(Debug, Clone)]
pub struct TimeoutError {
    /// What timed out
    pub operation: String,
    /// Timeout duration
    pub duration: Duration,
}

impl std::fmt::Display for TimeoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "timeout after {:?} while {}",
            self.duration, self.operation
        )
    }
}

impl std::error::Error for TimeoutError {}

/// Timeout configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeoutConfig {
    /// Total timeout for the operation
    pub total: Duration,
    /// Connection establishment timeout
    pub connect: Duration,
    /// Read timeout
    pub read: Duration,
    /// Write timeout
    pub write: Duration,
    /// Idle timeout for keep-alive connections
    pub idle: Duration,
}

impl Default for TimeoutConfig {
    fn default() -> Self {
        Self {
            total: Duration::from_secs(30),
            connect: Duration::from_secs(10),
            read: Duration::from_secs(20),
            write: Duration::from_secs(20),
            idle: Duration::from_secs(60),
        }
    }
}

impl TimeoutConfig {
    /// Create with custom total timeout
    #[must_use]
    pub fn with_total(duration: Duration) -> Self {
        Self {
            total: duration,
            ..Self::default()
        }
    }

    /// Create short timeout for health checks
    #[must_use]
    pub fn short() -> Self {
        Self {
            total: Duration::from_secs(5),
            connect: Duration::from_secs(2),
            read: Duration::from_secs(3),
            write: Duration::from_secs(3),
            idle: Duration::from_secs(10),
        }
    }

    /// Create long timeout for bulk operations
    #[must_use]
    pub fn long() -> Self {
        Self {
            total: Duration::from_secs(120),
            connect: Duration::from_secs(10),
            read: Duration::from_secs(60),
            write: Duration::from_secs(60),
            idle: Duration::from_secs(120),
        }
    }

    /// Check if a duration is within the total timeout
    #[must_use]
    pub fn is_within_total(&self, duration: Duration) -> bool {
        duration <= self.total
    }
}

/// Timeout tracker for a single request
#[derive(Debug, Clone)]
pub struct TimeoutTracker {
    /// Start time of the request
    start: Instant,
    /// Configuration
    config: TimeoutConfig,
}

impl TimeoutTracker {
    /// Create a new timeout tracker with default config
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            config: TimeoutConfig::default(),
        }
    }

    /// Create with custom config
    #[must_use]
    pub fn with_config(config: TimeoutConfig) -> Self {
        Self {
            start: Instant::now(),
            config,
        }
    }

    /// Get the elapsed time
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Check if the request has timed out
    #[must_use]
    pub fn is_timed_out(&self) -> bool {
        self.elapsed() > self.config.total
    }

    /// Get remaining time before timeout
    #[must_use]
    pub fn remaining(&self) -> Duration {
        self.config.total.saturating_sub(self.elapsed())
    }

    /// Check if connect timeout has been exceeded
    #[must_use]
    pub fn connect_timed_out(&self) -> bool {
        self.elapsed() > self.config.connect
    }

    /// Create a timeout error if timed out
    #[must_use]
    pub fn check_timeout(&self, operation: impl Into<String>) -> Result<(), TimeoutError> {
        if self.is_timed_out() {
            Err(TimeoutError {
                operation: operation.into(),
                duration: self.config.total,
            })
        } else {
            Ok(())
        }
    }
}

/// Global timeout manager for system-wide timeout settings
#[derive(Debug, Clone)]
pub struct GlobalTimeoutManager {
    default_config: Arc<Mutex<TimeoutConfig>>,
}

impl Default for GlobalTimeoutManager {
    fn default() -> Self {
        Self {
            default_config: Arc::new(Mutex::new(TimeoutConfig::default())),
        }
    }
}

impl GlobalTimeoutManager {
    /// Create a new global timeout manager
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the default timeout configuration
    pub fn set_default_config(&self, config: TimeoutConfig) {
        let mut default = self.default_config.lock().unwrap();
        *default = config;
    }

    /// Get the default timeout configuration
    #[must_use]
    pub fn default_config(&self) -> TimeoutConfig {
        *self.default_config.lock().unwrap()
    }

    /// Create a tracker with the default config
    #[must_use]
    pub fn create_tracker(&self) -> TimeoutTracker {
        TimeoutTracker::with_config(self.default_config())
    }
}

/// Timer for measuring durations
#[derive(Debug, Clone)]
pub struct DurationTimer {
    start: Option<Instant>,
    end: Option<Instant>,
    paused: bool,
    accumulated: Duration,
}

impl DurationTimer {
    /// Create a new timer (not started)
    #[must_use]
    pub fn new() -> Self {
        Self {
            start: None,
            end: None,
            paused: false,
            accumulated: Duration::ZERO,
        }
    }

    /// Start the timer
    pub fn start(&mut self) {
        self.start = Some(Instant::now());
        self.paused = false;
    }

    /// Stop the timer
    pub fn stop(&mut self) {
        if let Some(start) = self.start {
            self.end = Some(Instant::now());
            self.accumulated += start.elapsed();
            self.paused = false;
        }
    }

    /// Pause the timer
    pub fn pause(&mut self) {
        if let Some(start) = self.start {
            self.accumulated += start.elapsed();
            self.paused = true;
        }
    }

    /// Resume the timer
    pub fn resume(&mut self) {
        if self.paused {
            self.start = Some(Instant::now());
            self.paused = false;
        }
    }

    /// Get the total elapsed duration
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        if let Some(end) = self.end {
            return self.accumulated + (end - self.start.unwrap());
        }
        if let Some(start) = self.start {
            if !self.paused {
                return self.accumulated + start.elapsed();
            }
        }
        self.accumulated
    }

    /// Reset the timer
    pub fn reset(&mut self) {
        self.start = None;
        self.end = None;
        self.accumulated = Duration::ZERO;
        self.paused = false;
    }

    /// Get the duration as milliseconds
    #[must_use]
    pub fn as_millis(&self) -> u64 {
        self.elapsed().as_millis() as u64
    }

    /// Get the duration as seconds
    #[must_use]
    pub fn as_secs(&self) -> f64 {
        self.elapsed().as_secs_f64()
    }
}

impl Default for DurationTimer {
    fn default() -> Self {
        Self::new()
    }
}

/// Timeout result wrapper
#[derive(Debug, Clone)]
pub enum TimeoutResult<T> {
    /// Operation completed successfully
    Success(T),
    /// Operation timed out
    Timeout(Duration),
    /// Operation failed
    Error(String),
}

impl<T> TimeoutResult<T> {
    /// Unwrap the success value or panic
    #[must_use]
    pub fn unwrap(self) -> T {
        match self {
            TimeoutResult::Success(v) => v,
            TimeoutResult::Timeout(d) => panic!("timeout after {:?}", d),
            TimeoutResult::Error(e) => panic!("error: {}", e),
        }
    }

    /// Unwrap or return default
    #[must_use]
    pub fn unwrap_or(self, default: T) -> T {
        match self {
            TimeoutResult::Success(v) => v,
            _ => default,
        }
    }

    /// Map the success value
    pub fn map<U, F>(self, f: F) -> TimeoutResult<U>
    where
        F: FnOnce(T) -> U,
    {
        match self {
            TimeoutResult::Success(v) => TimeoutResult::Success(f(v)),
            TimeoutResult::Timeout(d) => TimeoutResult::Timeout(d),
            TimeoutResult::Error(e) => TimeoutResult::Error(e),
        }
    }
}

/// Execute a closure with a timeout
pub fn with_timeout<T, F>(config: TimeoutConfig, operation: F) -> TimeoutResult<T>
where
    F: FnOnce(&mut TimeoutTracker) -> Result<T, String>,
{
    let mut tracker = TimeoutTracker::with_config(config);

    match operation(&mut tracker) {
        Ok(value) => TimeoutResult::Success(value),
        Err(e) => {
            if tracker.is_timed_out() {
                TimeoutResult::Timeout(tracker.config.total)
            } else {
                TimeoutResult::Error(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::metrics::DurationTracker;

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
    fn timeout_tracker_check() {
        let tracker = TimeoutTracker::new();

        // Should not be timed out immediately
        assert!(!tracker.is_timed_out());
        // remaining() should be approximately equal to total (within 100ms tolerance)
        let diff = (tracker.config.total.as_millis() as i64
            - tracker.remaining().as_millis() as i64)
            .abs();
        assert!(
            diff < 100,
            "remaining should be approximately equal to total"
        );
    }

    #[test]
    fn duration_timer() {
        let mut timer = DurationTimer::new();

        timer.start();
        std::thread::sleep(Duration::from_millis(50));
        timer.stop();

        assert!(timer.as_millis() >= 50);
        assert!(timer.as_millis() < 200); // Allow for system scheduling variations
    }

    #[test]
    fn duration_timer_pause_resume() {
        let mut timer = DurationTimer::new();

        timer.start();
        std::thread::sleep(Duration::from_millis(30));
        timer.pause();

        std::thread::sleep(Duration::from_millis(50)); // This shouldn't count

        timer.resume();
        std::thread::sleep(Duration::from_millis(30));
        timer.stop();

        assert!(timer.as_millis() >= 60);
        assert!(timer.as_millis() < 120);
    }

    #[test]
    fn duration_tracker_create() {
        let tracker = DurationTracker::new();
        let _duration = tracker.elapsed();
    }
}
