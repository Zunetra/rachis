use actix_web::http::header::{COOKIE, HeaderMap, HeaderValue, SET_COOKIE, USER_AGENT};

use crate::cookies::{CookieOptions, InvalidCookie, build_set_cookie, find_cookie};

// === Cookies

/// Appends a `Set-Cookie` header built by [`build_set_cookie`].
pub fn set_cookie(
    headers: &mut HeaderMap,
    name: &str,
    value: &str,
    options: CookieOptions,
) -> Result<(), InvalidCookie> {
    let cookie = build_set_cookie(name, value, options)?;
    let header = HeaderValue::from_str(&cookie).map_err(|_| InvalidCookie(format!("header for {}", name)))?;
    headers.append(SET_COOKIE, header);
    return Ok(());
}

/// Deletes a cookie by sending it empty with `Max-Age=0`.
pub fn clear_cookie(headers: &mut HeaderMap, name: &str, secure: bool) -> Result<(), InvalidCookie> {
    return set_cookie(headers, name, "", CookieOptions::session(0, secure));
}

/// A cookie's value from the request headers, or `None` when missing or empty.
pub fn read_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    return find_cookie(headers.get_all(COOKIE).filter_map(|value| value.to_str().ok()), name);
}

// === Caller

/// The `User-Agent`, cut to 255 characters so it fits a typical column.
pub fn user_agent(headers: &HeaderMap) -> Option<String> {
    return headers.get(USER_AGENT).and_then(|value| value.to_str().ok()).map(crate::truncate_user_agent);
}
