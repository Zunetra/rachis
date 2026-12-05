use std::net::IpAddr;

use rachis_api::{ApiError, codes};

// === ClientIp

/// Whether `X-Forwarded-For` can be believed. With axum, expose it from app state with `FromRef`.
///
/// Only safe when every request arrives through a proxy that overwrites the header;
/// otherwise a caller can forge a fresh address per request and dodge rate limits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProxyTrust(pub bool);

/// Best-effort client address, mainly for rate-limit keys.
///
/// Uses the first `X-Forwarded-For` hop when [`ProxyTrust`] is on, then the socket peer,
/// then `"unknown"` when there is neither, as in in-process tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientIp(pub String);

impl ClientIp {
    /// Picks the address from the raw `X-Forwarded-For` value and the socket peer.
    pub fn resolve(forwarded_for: Option<&str>, peer: Option<IpAddr>, trust: ProxyTrust) -> Self {
        if trust.0 {
            let forwarded =
                forwarded_for.and_then(|v| v.split(',').next()).and_then(|v| v.trim().parse::<IpAddr>().ok());
            if let Some(ip) = forwarded {
                return ClientIp(ip.to_string());
            }
        }
        return ClientIp(peer.map(|ip| ip.to_string()).unwrap_or_else(|| "unknown".to_string()));
    }
}

// === ClientType

/// The header [`ClientType`] reads.
pub const CLIENT_TYPE_HEADER: &str = "x-client-type";

/// Which response shape the caller wants, from `X-Client-Type`.
///
/// It decides only the shape, such as cookies for `web` and tokens in the body for `app`,
/// never what the caller may do. A missing header means `web`, the safer shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientType {
    /// A browser, which must never receive tokens in a body.
    Web,
    /// A native app that stores tokens itself.
    App,
}

impl ClientType {
    /// Parses the raw header value; anything but missing, `web` or `app` is a 400.
    pub fn from_header(value: Option<&str>) -> Result<Self, ApiError> {
        return match value {
            None | Some("web") => Ok(ClientType::Web),
            Some("app") => Ok(ClientType::App),
            Some(_) => Err(ApiError::bad_request_with_code(
                "X-Client-Type must be \"web\" or \"app\"",
                codes::INVALID_CLIENT_TYPE,
            )),
        };
    }
}

// === User agent

/// A `User-Agent` value cut to 255 characters so it fits a typical column.
pub fn truncate_user_agent(value: &str) -> String {
    return value.chars().take(255).collect();
}
