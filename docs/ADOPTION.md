# Adopting rachis

How each Zunetra backend moves onto rachis, easiest first. No product uses it yet.
The designs are in [PLAN.md](PLAN.md).

## Rules for every move

- Move one concern per pull request: responses, then HTTP, then providers, then crypto.
- Delete the app's own copy in the same pull request, so two versions never live side by side.
- Keep the app's error codes. Clients depend on `code`.
- With 0.4, `?` turns constraint failures into a 409 or 422 instead of a 500. Handle duplicates explicitly on sign-up and invites, so the answer never reveals who has an account.
- With 0.5, replace `EmailError(text)` with the kind that fits, such as `EmailError::Rejected(text)`, and return a `Hit` from any `RateLimiter` of your own.
- Before moving password or token code, prove that an existing hash and an existing token still verify.
- Never run `Log*` providers in production. `LogEmailProvider` writes reset codes to the logs, and `LogPaymentProvider` accepts every webhook signature.

## 1. Amanu

It has only a health route, so almost nothing can break.

- [ ] Replace `src/error.rs` and `src/response.rs` with `rachis::api`. Errors change from `{ error }` to `{ message, success, code? }`.
- [ ] Move from axum to actix-web, with `rachis::http::actix::{extractors, protect}`.
- [ ] Keep `/health` as plain `ok`, and add `/health/ready`.
- [ ] Build API keys on `opaque_token`, `hash_token` and `token_prefix`.
- [ ] With 0.2: scan storage, upload limits and webhook signing.
- [ ] With 0.2: recognition jobs and webhook delivery.

## 2. Ofin

Success and error bodies already have the same basic shape.

- [ ] Replace `src/error.rs` and `src/response.rs`. The constructors differ slightly: `ApiError::NotFound(..)` becomes `ApiError::not_found(..)`, and `Internal(..)` becomes `ApiError::internal(..)`.
- [ ] Move from axum to actix-web, replacing `src/hardening.rs` with `rachis::http::actix::{extractors, protect}`. Framework errors, such as an unknown route, become JSON, and responses gain a request id.
- [ ] With 0.5: replace `src/rate_limit.rs`. `Retry-After` stays the time left, as it is today. National can use Redis; stations stay in memory.
- [ ] Replace `src/email.rs`, with Mailtrap on national.
- [ ] With 0.2: evidence storage, local on stations and R2 on national, and `JwtKeys`.
- [ ] With 0.2: step-up authentication.
- [ ] Last: replace `src/crypto.rs`, once existing password hashes are proven to verify.

Its sync, access rules and database code stay in Ofin.

## 3. Atlas

- [ ] Replace the error, response, crypto, rate limit and email files one at a time.
- [ ] Keep the sales and payment error codes in Atlas.
- [ ] With 0.4: delete its own `sqlx` mapping. `ALREADY_EXISTS` stays the same. `INVALID_REFERENCE` (400) becomes `REFERENCE_CONFLICT` (409), and `INVALID_VALUE` moves from 400 to 422, so update the clients and tests that use them.
- [ ] With 0.2: `JwtKeys` for staff and shop sessions.
- [ ] With 0.2: email delivery through `rachis-pg`. Today it sends while holding the database transaction open.
- [ ] With 0.5: schedules for the evening summary and payment expiry, `on_dead` for operational issues, and public files for product photos.

## 4. Klassivox

It is the largest and is in active use, so it moves last, after the other three have proven the crates.

- [ ] Start with the error and response types, keeping the OpenAPI output unchanged through the `openapi` feature.
- [ ] With 0.4: replace its foreign key checks with `on_foreign_key`. On Postgres 18, `is_foreign_key_violation` misses deletes blocked by `ON DELETE RESTRICT`.
- [ ] Then crypto, rate limiting, email, SMS and storage.
- [ ] Keep its Paystack provider, which also covers subaccounts, settlements, refunds and transfers.
- [ ] Keep its notification worker, which has quiet hours, push caps and wallet charges built in.
