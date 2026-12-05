# rachis-http

Standard middleware stack and request helpers for Rust web backends.

The core has no framework dependency: `ClientIp::resolve`, `ClientType::from_header`, `cookies::build_set_cookie`, `cookies::find_cookie`, `truncate_user_agent` and `HttpConfig`/`CorsConfig` (`extra_allowed_headers` is a `Vec<String>`). The `axum` feature (default) adds:

- `apply`: request id, tracing span, CORS, timeout, body limits and security headers, plus JSON error bodies for the 404, 405, 408, 413 and extractor rejections axum produces itself.
- `ClientIp` (with `ProxyTrust`), `ClientType` and `user_agent`.
- `set_cookie`, `clear_cookie` and `read_cookie` on a `HeaderMap`. Cookie writing always refuses attribute injection.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
