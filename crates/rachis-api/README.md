# rachis-api

Shared HTTP error and response envelope shapes for Rust web backends.

- `ApiError`: one variant per 4xx and 5xx, rendered as `{ message, success: false, code?, data?, fields? }`.
- `ApiResponse` and `ApiEnvelope`: every 2xx, rendered as `{ message, data, success: true }`.
- `ApiRedirect`: every 3xx, with no body.
- `PageQuery` and `Page`: cursor pages for list endpoints, with no count query.
- `ApiError::invalid_credentials()`: the one 401 every failed login returns.

The core has no framework dependency: `render()` on each type returns a `u16` status, string headers and JSON body. Use `status_code()` and `from_status_code()` there; `.header()` takes string names.

Features: `axum` (default) adds `IntoResponse` for every type plus `status()` and `from_status()` taking axum's `StatusCode`. `sqlx`, `argon2` and `jwt` add `From` conversions into `ApiError`; `openapi` derives `utoipa::ToSchema`.

See the [repository README](https://github.com/Zunetra/rachis#readme) for the full picture. Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
