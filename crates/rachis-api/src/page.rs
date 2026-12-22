use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::{ApiError, codes};

// === PageQuery

/// The query string of a list endpoint: `?limit=20&cursor=...`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PageQuery {
    /// How many items to return.
    pub limit: Option<u32>,
    /// `next_cursor` from the previous page. Missing means the first page.
    pub cursor: Option<String>,
}

impl PageQuery {
    /// Checks the limit and reads the cursor.
    ///
    /// `C` is whatever identifies the last row of a page in the query's sort order, such as
    /// an id or `(created_at, id)`. It must be unique per row, or items sharing a value are skipped.
    pub fn resolve<C: DeserializeOwned>(&self, default_limit: u32, max_limit: u32) -> Result<PageRequest<C>, ApiError> {
        let limit = self.limit.unwrap_or(default_limit);
        if !(1..=max_limit).contains(&limit) {
            return Err(ApiError::bad_request_with_code(
                format!("Limit must be between 1 and {}.", max_limit),
                codes::INVALID_PAGE_LIMIT,
            ));
        }
        let after = match &self.cursor {
            Some(cursor) => Some(decode_cursor(cursor).ok_or_else(|| {
                ApiError::bad_request_with_code("That page link is not valid.", codes::INVALID_CURSOR)
            })?),
            None => None,
        };
        return Ok(PageRequest { limit, after });
    }
}

/// A checked [`PageQuery`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest<C> {
    /// How many items the page may hold.
    pub limit: u32,
    /// Return only rows after this one. `None` on the first page.
    pub after: Option<C>,
}

impl<C> PageRequest<C> {
    /// The SQL `LIMIT` to use: one more than the page holds, which shows whether another page exists.
    pub fn fetch_limit(&self) -> i64 {
        return i64::from(self.limit) + 1;
    }
}

// === Page

/// One page of a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Page<T> {
    /// The items, in the query's order.
    pub items: Vec<T>,
    /// Send this back as `cursor` for the next page. `null` on the last one.
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    /// Builds a page from rows fetched with [`PageRequest::fetch_limit`].
    ///
    /// `cursor_of` returns the same type the query was resolved with.
    pub fn from_rows<C: Serialize>(
        mut rows: Vec<T>,
        limit: u32,
        cursor_of: impl Fn(&T) -> C,
    ) -> Result<Self, ApiError> {
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let next_cursor = match rows.last() {
            Some(last) if has_more => Some(encode_cursor(&cursor_of(last))?),
            _ => None,
        };
        return Ok(Page { items: rows, next_cursor });
    }

    /// The same page with every item converted, such as from a row to its response type.
    pub fn map<U>(self, convert: impl FnMut(T) -> U) -> Page<U> {
        return Page { items: self.items.into_iter().map(convert).collect(), next_cursor: self.next_cursor };
    }
}

// === Cursors

// Hex of the JSON value: safe in a URL, and clearly not something for clients to build themselves.
fn encode_cursor<C: Serialize>(cursor: &C) -> Result<String, ApiError> {
    let json = serde_json::to_vec(cursor).map_err(ApiError::internal)?;
    return Ok(json.iter().map(|byte| format!("{:02x}", byte)).collect());
}

fn decode_cursor<C: DeserializeOwned>(cursor: &str) -> Option<C> {
    if !cursor.len().is_multiple_of(2) {
        return None;
    }
    let mut json = Vec::with_capacity(cursor.len() / 2);
    for pair in cursor.as_bytes().chunks(2) {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        json.push(((high << 4) | low) as u8);
    }
    return serde_json::from_slice(&json).ok();
}
