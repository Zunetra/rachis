//! The framework-free rules every adapter is built on.

use std::net::IpAddr;

use rachis_http::cookies::{CookieOptions, build_set_cookie, find_cookie};
use rachis_http::{ClientIp, ClientType, ProxyTrust, truncate_user_agent};

#[test]
fn client_ip_trusts_forwarded_for_only_when_told_to() {
    let peer: Option<IpAddr> = Some("10.0.0.1".parse().unwrap());
    let forwarded = Some("203.0.113.9, 10.0.0.1");
    assert_eq!(ClientIp::resolve(forwarded, peer, ProxyTrust(false)).0, "10.0.0.1");
    assert_eq!(ClientIp::resolve(forwarded, peer, ProxyTrust(true)).0, "203.0.113.9");
    assert_eq!(ClientIp::resolve(Some("junk"), peer, ProxyTrust(true)).0, "10.0.0.1");
    assert_eq!(ClientIp::resolve(None, None, ProxyTrust(true)).0, "unknown");
}

#[test]
fn client_type_defaults_to_web_and_rejects_junk() {
    assert_eq!(ClientType::from_header(None).unwrap(), ClientType::Web);
    assert_eq!(ClientType::from_header(Some("app")).unwrap(), ClientType::App);
    assert_eq!(ClientType::from_header(Some("tv")).unwrap_err().status_code(), 400);
}

#[test]
fn cookie_strings_build_and_parse() {
    let header = build_set_cookie("session", "abc123", CookieOptions::session(3600, true)).unwrap();
    assert_eq!(header, "session=abc123; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax; Secure");
    assert!(build_set_cookie("session", "a; Domain=evil.test", CookieOptions::session(60, true)).is_err());
    assert!(build_set_cookie("", "x", CookieOptions::session(60, true)).is_err());

    assert_eq!(find_cookie(["theme=dark; session=abc123"], "session").as_deref(), Some("abc123"));
    assert_eq!(find_cookie(["session="], "session"), None);
}

#[test]
fn user_agents_are_capped() {
    assert_eq!(truncate_user_agent(&"x".repeat(300)).len(), 255);
}
