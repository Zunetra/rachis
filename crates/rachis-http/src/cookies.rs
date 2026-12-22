//! `HttpOnly` cookie writing and reading.
//!
//! [`build_set_cookie`] and [`find_cookie`] work on plain strings for any framework;
//! with the `axum` feature, [`set_cookie`], [`clear_cookie`] and [`read_cookie`] work on a `HeaderMap`.
//! The `actix` module has the same three for actix-web's own `HeaderMap`.

// === Options

/// The `SameSite` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    /// Never sent on cross-site requests.
    Strict,
    /// Sent on top-level navigation, so a user following an emailed link stays logged in.
    Lax,
    /// Always sent; browsers require `Secure` with it.
    None,
}

/// Cookie attributes. Cookies are always `HttpOnly` with `Path=/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CookieOptions {
    /// Lifetime in seconds; 0 deletes the cookie.
    pub max_age_secs: u64,
    /// Adds `Secure`. Off only for plain-http local development.
    pub secure: bool,
    /// The `SameSite` attribute.
    pub same_site: SameSite,
}

impl CookieOptions {
    /// `SameSite=Lax`, the usual choice for a session cookie.
    pub fn session(max_age_secs: u64, secure: bool) -> Self {
        return CookieOptions { max_age_secs, secure, same_site: SameSite::Lax };
    }
}

/// A cookie name or value that would break the header, such as one containing `;`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid cookie: {0}")]
pub struct InvalidCookie(pub String);

// === Core

/// The `Set-Cookie` header value, refusing names and values that would inject attributes.
pub fn build_set_cookie(name: &str, value: &str, options: CookieOptions) -> Result<String, InvalidCookie> {
    if name.is_empty() || !is_cookie_safe(name) {
        return Err(InvalidCookie(format!("name {:?}", name)));
    }
    if !is_cookie_safe(value) {
        return Err(InvalidCookie(format!("value for {}", name)));
    }

    let same_site = match options.same_site {
        SameSite::Strict => "Strict",
        SameSite::Lax => "Lax",
        SameSite::None => "None",
    };
    let secure = if options.secure { "; Secure" } else { "" };
    return Ok(format!(
        "{}={}; Path=/; Max-Age={}; HttpOnly; SameSite={}{}",
        name, value, options.max_age_secs, same_site, secure
    ));
}

/// A cookie's value from the request's `Cookie` header values, or `None` when missing or empty.
pub fn find_cookie<'a>(cookie_headers: impl IntoIterator<Item = &'a str>, name: &str) -> Option<String> {
    return cookie_headers
        .into_iter()
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
        .filter(|value| !value.is_empty());
}

// RFC 6265 cookie-octets: no controls, whitespace, quotes, commas, semicolons or backslashes.
fn is_cookie_safe(input: &str) -> bool {
    return input.bytes().all(|b| matches!(b, 0x21 | 0x23..=0x2B | 0x2D..=0x3A | 0x3C..=0x5B | 0x5D..=0x7E));
}

// === axum

#[cfg(feature = "axum")]
pub use with_axum::{clear_cookie, read_cookie, set_cookie};

#[cfg(feature = "axum")]
mod with_axum {
    use axum::http::header::{COOKIE, SET_COOKIE};
    use axum::http::{HeaderMap, HeaderValue};

    use super::{CookieOptions, InvalidCookie, build_set_cookie, find_cookie};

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
        return find_cookie(headers.get_all(COOKIE).iter().filter_map(|value| value.to_str().ok()), name);
    }
}
