# rachis plan

How rachis grows from 0.1. A ticked box means the code is written; a version is finished when its "done when" list is ticked too.
The README holds the short version; this file holds the designs and the build order.

## What belongs in rachis

Something is added when both are true:

1. Two products need it, or one needs it now.
2. It carries no product rules.

These stay in each product, because they differ in every one: roles, permissions, tenant scoping, session tables, business schemas, Ofin's station sync and Amanu's recognition models.

## Decisions

| Decision | Reason |
| --- | --- |
| 0.2 adds one new crate, `rachis-pg` | Jobs and idempotency both need Postgres, and no other crate should pull in a database. |
| Everything else goes in the existing crates, behind features | A new crate name needs its own first publish and trusted publishing setup. JWT and webhook signing go in `rachis-crypto`, server startup goes in `rachis-http`, all behind features. |
| Breaking changes land together in 0.2 | No product depends on rachis yet, so they cost nothing now. |
| Apps own their migrations | Klassivox uses row level security and Atlas uses its own schema, so rachis documents the SQL and each app copies it into its own migration. |
| Files stay in memory in 0.2 | Scans and evidence photos fit. Streaming waits until a product needs large video. |

## 0.2: files, tokens, webhooks and startup

### 1. File storage (`rachis-providers`)

For Amanu's scans and Ofin's evidence.

- [x] `StorageProvider::get(key)` returns the stored bytes.
- [x] `StorageProvider::delete(key)` succeeds when the file is already gone, so a cleanup can run again safely.
- [x] `StorageError` becomes an enum with `NotFound`, `InvalidKey` and `Provider`, so a missing file can be a 404.
- [x] `ContentDisposition::header_value` also strips control characters from filenames, and encodes names with non-ASCII letters.
- [x] `LocalStorageProvider`, feature `local`, for Ofin stations that work offline.
  - Refuses keys that are empty, absolute or contain `..`.
  - Writes to a temporary file, syncs it, then renames it, so a power cut never leaves half a file under a real key.
  - Creates links to a route in the app, signed with HMAC and an expiry. The app calls `verify_link` before serving the file.

**Tests:** save, read and delete for local and log storage; path traversal refused; expired or altered links refused; reading a missing file gives `NotFound`.

### 2. Upload limits per route (`rachis-http`)

`apply` puts one body limit and one timeout around the whole router, and a route inside cannot raise either. Large scans on slow connections need both raised.

- [x] `RouteLimits { path, max_body_bytes, request_timeout }`, matched against axum's route pattern.
- [x] `HttpConfig::new(max_body_bytes, request_timeout)`, then `.cors(..)` and `.route_limits(..)`. Later settings can then be added without breaking anyone.
- [x] Every other route keeps the defaults.

**Tests:** a large body passes on the raised route and gets 413 elsewhere; a slow request passes on the raised route and gets 408 elsewhere; nested routers match their full pattern.

### 3. JWTs (`rachis-crypto`, feature `jwt`)

Klassivox, Atlas and Ofin each sign their own.

- [x] `JwtKeys` built from a secret, issuer and audience. Secrets under 32 bytes are refused.
- [x] `sign(token_type, claims, ttl)` and `verify(token_type, token)`, generic over the app's own claims. rachis sets `iat`, `exp`, `iss`, `aud` and `typ`.
- [x] `typ` is always checked, so one kind of token can never pass as another.
- [x] Previous secrets still verify but never sign, so a secret can be rotated without signing everyone out.
- [x] `verify_ignoring_expiry`, for Ofin's offline station sessions. The signature, issuer, audience and type are still checked.
- [x] A bad token becomes a 401 `INVALID_TOKEN`. The existing `jwt` conversion in `rachis-api` treats it as a 500, so the umbrella feature must not route verification errors through it.

**Tests:** round trip with custom claims; expired, wrong issuer, wrong audience, wrong type and altered tokens refused; rotation works; a short secret is refused.

### 4. Webhook signing (`rachis-crypto`, feature `webhook`)

Amanu sends signed webhooks and Ofin receives them. Paystack verification already works in `PaystackProvider`.

- [x] `sign_webhook(secret, timestamp, body)` returns `t=<unix>,v1=<hex>`: HMAC-SHA256 over the timestamp, a dot and the raw body.
- [x] `verify_webhook(secrets, header, body, now, tolerance)`, with five minutes as the suggested tolerance. It accepts several secrets for rotation.
- [x] `verify_hmac_sha256` and `verify_hmac_sha512` for providers that sign only the body, such as Mailtrap and Paystack. `PaystackProvider` moves onto the shared version.

**Tests:** a fixed known signature; altered body, old timestamp, wrong secret and malformed header refused; rotation works.

### 5. Message ids (`rachis-providers`)

Klassivox matches delivery reports to messages, but rachis drops the id.

- [x] Email and SMS `send` return a `SendReceipt { provider_id: Option<String> }`.

### 6. Startup and shutdown (`rachis-http`, feature `server`)

- [x] `serve(listener, router)` finishes running requests on SIGINT or SIGTERM and supplies the caller's address to `ClientIp`.
- [x] `shutdown_signal()` on its own, for apps that also stop background workers.
- [x] `init_tracing(default_filter, json)`, where `RUST_LOG` overrides the filter.

**Tests:** a request in progress when shutdown starts still gets its response.

### This part is done when

- [x] The quickstart example uses the new pieces.
- [x] The README, crate READMEs, changelog and release notes describe what shipped.
- [x] CI passes, including each feature on its own and Rust 1.88.
- [ ] Amanu runs on it.

## 0.2: jobs, idempotency and pages

### 1. Background jobs (`rachis-pg`)

Klassivox and Atlas each have a claim and retry loop. Amanu needs one for recognition jobs and webhook delivery.

- [x] `enqueue(conn, kind, payload, options)` runs in the caller's transaction, so a job exists only if the change that caused it was saved. Options are run time, attempt limit and a key that prevents duplicates.
- [x] Workers claim with `FOR UPDATE SKIP LOCKED` in a short transaction, then run the job outside it, so a slow provider never holds a lock.
- [x] A claim expires. If a worker dies, another picks the job up.
- [x] A worker can only finish a job while it still holds the claim.
- [x] Failures retry with exponential backoff and jitter, then become `dead` with the last error kept.
- [x] Workers stop claiming on shutdown and finish what they hold.

Delivery is at least once, so every handler must be safe to run twice.

Not covered: Klassivox's quiet hours, push caps and wallet charges stay in Klassivox. Ofin stations use SQLite, which has no `SKIP LOCKED`, so they keep their own outbox.

**Tests, against real Postgres:** two workers never run one claim together; an expired claim is picked up; a worker that lost its claim cannot finish the job; rollback leaves no job; retries end in `dead`.

### 2. Idempotency keys (`rachis-pg`)

- [x] Reads and checks the `Idempotency-Key` header, up to 200 characters.
- [x] Reserves the key inside the caller's transaction before the work starts, so two identical requests at once apply only once.
- [x] Stores the response in that same transaction and replays it for 24 hours.
- [x] The same key with a different body gets a 409 `IDEMPOTENCY_CONFLICT`.
- [x] Keys are scoped by a string the app chooses, such as an API key id.

**Tests:** replay, two requests at once, changed body, expiry, and rollback freeing the key.

### 3. Pages (`rachis-api`)

- [x] `Page<T> { items, next_cursor }` and `PageQuery { limit, cursor }`, with a default and a maximum limit.
- [x] `Page::from_rows` takes one row more than the limit to learn whether another page exists, with no count query.
- [x] Cursors are opaque text, and a bad one is a 400.

### This part is done when

- [x] CI runs the `rachis-pg` tests against a Postgres service.
- [x] `rachis-pg` is in the release workflow's crate list.
- [ ] `rachis-pg` has had its first manual publish and trusted publishing is set up.
- [ ] Amanu's webhook delivery runs on it.

## 0.2: second factor

Klassivox has this working. Ofin needs it because its step-up check always refuses.

- [x] `rachis-crypto`, feature `totp`: secrets, `otpauth://` links, and verification that allows one step of clock drift and refuses a reused code.
- [x] Recovery codes: generate, normalise and hash.
- [x] `rachis-crypto`, feature `seal`: ChaCha20-Poly1305 encryption for stored secrets, with a key id so keys can be rotated.
- [x] The app supplies the key derivation labels, so Klassivox can keep reading the secrets it has already stored.

Each app still decides which actions need a second factor and stores its own rows.

**Tests:** the RFC 6238 test values, reuse refused, drift limits, altered ciphertext refused, and a value in the format Klassivox stores opens.

## 0.3: actix-web

Amanu and Ofin are moving to actix-web. Klassivox and Atlas stay on axum. Neither framework is on by default.

- [x] Feature `actix` on `rachis-api`, `rachis-http`, `rachis-pg` and `rachis`.
- [x] Errors, responses and redirects returned straight from handlers.
- [x] The same request ids, tracing, CORS, error bodies, limits and security headers as `apply`, including limits per route.
- [x] `ClientIp`, `ClientType` and `IdempotencyKey` as extractors, and the cookie helpers.
- [x] Startup and clean shutdown: actix's `HttpServer` already finishes running requests, so rachis adds only `init_tracing` and `shutdown_signal`.

**Tests:** the axum behaviour tests, repeated through an actix app.

### This part is done when

- [ ] CI passes with both adapters on together and each on its own.
- [ ] Amanu runs on it.

## 0.5: repeating jobs, public files and clearer failures

Atlas needs these for its first shop. The keys are from its roadmap.

- [x] `ProviderError` says what to do next: `Rejected`, `Temporary`, `Credentials` or `Unknown` (`v1.rachis.errors`).
  - `Unknown` is separate because a timed-out refund may have worked, and repeating it would pay twice.
  - rachis does not turn it into a `JobError` itself: repeating is fine for an email and wrong for a payment, so the app decides.
- [x] Every provider call that goes through `reqwest` has a timeout.
- [x] Jobs repeat daily, weekly or at an interval, once however many workers there are (`v1.rachis.schedule`).
  - Postgres works out local times, so rachis needs no time zone library.
  - A worker only runs a schedule that matches its own, so old and new versions can overlap during a deploy.
- [x] `on_dead` runs in the transaction that marks a job `dead`, including when a worker crashed on the last attempt.
- [x] Public files with a lasting address (`v1.rachis.public-files`). They live in their own bucket or folder, because R2 makes a whole bucket public and never one file.
- [x] `Retry-After` is the time left in the window. Ofin's own limiter already does this.

**Tests:** each HTTP status and a silent provider; two or more workers run a due schedule once; missed runs become one; a changed schedule moves; a failing `on_dead` leaves the job `dead`; public and private files never mix.

### This part is done when

- [ ] CI passes.
- [ ] Atlas sends its email and evening summary on it.

## 0.6: payments and messages

Atlas needs these for v1.1, so they must not hold up its first shop.

- [ ] Payments (`v1.rachis.payments`): verify, full and partial refunds, typed webhook events, allowed channels, and transfer accounts that expire. Klassivox's `payment_provider.rs` has working refunds to adapt.
- [ ] Messages (`v1.rachis.messages`): WhatsApp templates and signed delivery reports through Termii.
- [ ] Find out first: whether Termii forwards replies such as STOP, and how Paystack's permanent accounts per customer work.

## Not scheduled

| Idea | Waiting for |
| --- | --- |
| Streaming uploads and downloads | Files too large to hold in memory |
| Paystack subaccounts and transfers to banks | A second product that needs them; only Klassivox does today |
| Push notifications | A second product that needs them |

## What is next

| Step | Work |
| --- | --- |
| 1 | Release 0.5 |
| 2 | Move Atlas's email worker onto `rachis-pg`, following [ADOPTION.md](ADOPTION.md) |
| 3 | Move the rest of Ofin's modules, and add its step-up authentication |
| 4 | Build 0.6 |
