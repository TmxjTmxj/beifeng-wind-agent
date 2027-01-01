//! Pagination framework for connector data fetching.
//!
//! Supports:
//! - Offset pagination (skip/take)
//! - Cursor pagination (for efficient large dataset navigation)

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Pagination strategy selector
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaginationStrategy {
    /// Offset-based pagination: limit results and skip previous pages
    Offset { limit: usize, offset: usize },
    /// Cursor-based pagination: use position markers for efficient navigation
    Cursor {
        limit: usize,
        after: Option<String>,
        before: Option<String>,
    },
}

impl Default for PaginationStrategy {
    fn default() -> Self {
        Self::Offset {
            limit: 50,
            offset: 0,
        }
    }
}

impl PaginationStrategy {
    /// Create offset pagination
    #[must_use]
    pub fn offset(limit: usize, offset: usize) -> Self {
        Self::Offset { limit, offset }
    }

    /// Create cursor pagination with 'after' marker
    #[must_use]
    pub fn cursor_after(cursor: impl Into<String>) -> Self {
        Self::Cursor {
            limit: 50,
            after: Some(cursor.into()),
            before: None,
        }
    }

    /// Create cursor pagination with 'before' marker
    #[must_use]
    pub fn cursor_before(cursor: impl Into<String>) -> Self {
        Self::Cursor {
            limit: 50,
            after: None,
            before: Some(cursor.into()),
        }
    }

    /// Create cursor pagination with limit
    #[must_use]
    pub fn with_limit(self, limit: usize) -> Self {
        match self {
            PaginationStrategy::Offset { offset, .. } => {
                PaginationStrategy::Offset { limit, offset }
            }
            PaginationStrategy::Cursor { after, before, .. } => PaginationStrategy::Cursor {
                limit,
                after,
                before,
            },
        }
    }

    /// Get the limit (max results per page)
    #[must_use]
    pub fn limit(&self) -> usize {
        match self {
            PaginationStrategy::Offset { limit, .. } => *limit,
            PaginationStrategy::Cursor { limit, .. } => *limit,
        }
    }

    /// Check if this is offset pagination
    #[must_use]
    pub fn is_offset(&self) -> bool {
        matches!(self, PaginationStrategy::Offset { .. })
    }

    /// Check if this is cursor pagination
    #[must_use]
    pub fn is_cursor(&self) -> bool {
        matches!(self, PaginationStrategy::Cursor { .. })
    }
}

/// Pagination metadata for responses
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaginationInfo {
    /// Current page number (for offset pagination)
    pub page: usize,
    /// Current cursor (for cursor pagination)
    pub cursor: Option<String>,
    /// Number of results returned
    pub count: usize,
    /// Max results per page
    pub limit: usize,
    /// Total results available (if known)
    pub total: Option<usize>,
    /// Whether more results are available
    pub has_more: bool,
}

impl PaginationInfo {
    /// Create pagination info for first page
    #[must_use]
    pub fn first_page(limit: usize) -> Self {
        Self {
            page: 1,
            cursor: None,
            count: 0,
            limit,
            total: None,
            has_more: false,
        }
    }

    /// Create pagination info indicating more results
    #[must_use]
    pub fn with_more(limit: usize, has_more: bool) -> Self {
        Self {
            limit,
            has_more,
            ..Self::first_page(limit)
        }
    }

    /// Create pagination info with total count
    #[must_use]
    pub fn with_total(limit: usize, total: usize) -> Self {
        Self {
            limit,
            total: Some(total),
            ..Self::first_page(limit)
        }
    }

    /// Check if there are more pages
    #[must_use]
    pub fn has_next_page(&self) -> bool {
        self.has_more
    }

    /// Calculate next offset for offset pagination
    #[must_use]
    pub fn next_offset(&self) -> usize {
        self.page * self.limit
    }

    /// Check if we've reached the end
    #[must_use]
    pub fn is_last_page(&self) -> bool {
        !self.has_more
    }
}

/// Request builder with pagination support
#[derive(Debug, Clone, Default)]
pub struct PaginatedRequest {
    /// Pagination strategy
    pub pagination: PaginationStrategy,
    /// Additional query parameters
    pub params: BTreeMap<String, String>,
}

impl PaginatedRequest {
    /// Create a new paginated request with default pagination
    #[must_use]
    pub fn new() -> Self {
        Self {
            pagination: PaginationStrategy::default(),
            params: BTreeMap::new(),
        }
    }

    /// Create with specific pagination
    #[must_use]
    pub fn with_pagination(pagination: PaginationStrategy) -> Self {
        Self {
            pagination,
            ..Self::new()
        }
    }

    /// Add a query parameter
    pub fn with_param(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }

    /// Set limit on the pagination
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.pagination = self.pagination.with_limit(limit);
        self
    }

    /// Set offset pagination
    #[must_use]
    pub fn with_offset(mut self, limit: usize, offset: usize) -> Self {
        self.pagination = PaginationStrategy::Offset { limit, offset };
        self
    }

    /// Set cursor pagination with 'after'
    #[must_use]
    pub fn with_cursor_after(mut self, cursor: impl Into<String>) -> Self {
        self.pagination = PaginationStrategy::cursor_after(cursor);
        self
    }

    /// Set cursor pagination with 'before'
    #[must_use]
    pub fn with_cursor_before(mut self, cursor: impl Into<String>) -> Self {
        self.pagination = PaginationStrategy::cursor_before(cursor);
        self
    }

    /// Get the current limit
    #[must_use]
    pub fn limit(&self) -> usize {
        self.pagination.limit()
    }

    /// Get the current offset (for offset pagination)
    #[must_use]
    pub fn offset(&self) -> Option<usize> {
        match &self.pagination {
            PaginationStrategy::Offset { offset, .. } => Some(*offset),
            PaginationStrategy::Cursor { .. } => None,
        }
    }

    /// Get the cursor value
    #[must_use]
    pub fn cursor(&self) -> Option<&str> {
        match &self.pagination {
            PaginationStrategy::Offset { .. } => None,
            PaginationStrategy::Cursor { after, before, .. } => {
                after.as_deref().or(before.as_deref())
            }
        }
    }
}

/// Builder for constructing paginated requests
#[derive(Debug, Clone)]
pub struct PaginationBuilder {
    limit: usize,
    offset: usize,
    cursor: Option<String>,
    before: bool,
}

impl PaginationBuilder {
    /// Create a new pagination builder
    #[must_use]
    pub fn new() -> Self {
        Self {
            limit: 50,
            offset: 0,
            cursor: None,
            before: false,
        }
    }

    /// Set page limit
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// Set page offset
    pub fn offset(mut self, offset: usize) -> Self {
        self.offset = offset;
        self
    }

    /// Set cursor pagination
    pub fn cursor(mut self, cursor: impl Into<String>) -> Self {
        self.cursor = Some(cursor.into());
        self
    }

    /// Set 'before' cursor pagination
    pub fn before(mut self, cursor: impl Into<String>) -> Self {
        self.cursor = Some(cursor.into());
        self.before = true;
        self
    }

    /// Build the pagination strategy
    #[must_use]
    pub fn build(self) -> PaginationStrategy {
        if let Some(cursor) = self.cursor {
            if self.before {
                PaginationStrategy::Cursor {
                    limit: self.limit,
                    after: None,
                    before: Some(cursor),
                }
            } else {
                PaginationStrategy::Cursor {
                    limit: self.limit,
                    after: Some(cursor),
                    before: None,
                }
            }
        } else {
            PaginationStrategy::Offset {
                limit: self.limit,
                offset: self.offset,
            }
        }
    }

    /// Build a complete paginated request
    #[must_use]
    pub fn build_request(self) -> PaginatedRequest {
        PaginatedRequest::with_pagination(self.build())
    }
}

/// Trait for types that support pagination
pub trait Paginated {
    /// Get the pagination info from self
    fn pagination_info(&self) -> Option<&PaginationInfo>;

    /// Get the pagination info as mutable
    fn pagination_info_mut(&mut self) -> Option<&mut PaginationInfo>;

    /// Check if there are more results
    fn has_more(&self) -> bool {
        self.pagination_info()
            .map(|info| info.has_more)
            .unwrap_or(false)
    }
}

impl Paginated for PaginationInfo {
    fn pagination_info(&self) -> Option<&PaginationInfo> {
        Some(self)
    }

    fn pagination_info_mut(&mut self) -> Option<&mut PaginationInfo> {
        Some(self)
    }
}

impl Paginated for PaginatedRequest {
    fn pagination_info(&self) -> Option<&PaginationInfo> {
        None
    }

    fn pagination_info_mut(&mut self) -> Option<&mut PaginationInfo> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_pagination() {
        let paginated = PaginatedRequest::new();
        assert_eq!(paginated.limit(), 50);
        assert_eq!(paginated.offset(), Some(0));
    }

    #[test]
    fn offset_pagination() {
        let paginated = PaginatedRequest::new().with_offset(20, 40);

        assert_eq!(paginated.limit(), 20);
        assert_eq!(paginated.offset(), Some(40));
        assert!(paginated.pagination.is_offset());
    }

    #[test]
    fn cursor_pagination() {
        let paginated = PaginatedRequest::new().with_cursor_after("cursor-123");

        assert_eq!(paginated.cursor(), Some("cursor-123"));
        assert!(paginated.pagination.is_cursor());
    }

    #[test]
    fn pagination_builder() {
        let pagination = PaginationBuilder::new().limit(100).offset(200).build();

        assert_eq!(pagination.limit(), 100);
        assert!(matches!(
            pagination,
            PaginationStrategy::Offset { offset: 200, .. }
        ));
    }

    #[test]
    fn builder_cursor_pagination() {
        let pagination = PaginationBuilder::new().cursor("next-page").build();

        assert!(matches!(
            pagination,
            PaginationStrategy::Cursor { after: Some(_), .. }
        ));
    }

    #[test]
    fn builder_before_cursor() {
        let pagination = PaginationBuilder::new().before("prev-page").build();

        assert!(matches!(
            pagination,
            PaginationStrategy::Cursor {
                before: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn pagination_info_tracking() {
        let mut info = PaginationInfo::first_page(50);
        info.count = 50;
        info.has_more = true;

        assert_eq!(info.page, 1);
        assert_eq!(info.limit, 50);
        assert_eq!(info.next_offset(), 50);
        assert!(info.has_next_page());
    }

    #[test]
    fn pagination_info_with_total() {
        let info = PaginationInfo::with_total(25, 100);

        assert_eq!(info.limit, 25);
        assert_eq!(info.total, Some(100));
        assert!(info.total.unwrap() > info.count);
    }
}
