//! What each crate is for, as the tour shows it. Written by hand, and tests
//! check it against the manifests and the READMEs, so a crate cannot be added,
//! renamed or quoted wrongly without the tour noticing.

/// One crate as the tour shows it.
pub struct CrateInfo {
    /// The crate name on crates.io.
    pub name: &'static str,
    /// The sidebar section the crate sits under: Start, Web, Security or Data.
    pub section: &'static str,
    /// One line on what it is.
    pub summary: &'static str,
    /// A short paragraph on what it does and how it fits with the others.
    pub about: &'static str,
    /// When to reach for it, in one sentence.
    pub use_when: &'static str,
    /// Each feature, and what turning it on adds, as a noun phrase.
    pub features: &'static [(&'static str, &'static str)],
    /// The other rachis crates it builds on.
    pub depends_on: &'static [&'static str],
    /// What the excerpt below shows.
    pub snippet_title: &'static str,
    /// Rust copied verbatim from the crate's README. A test checks it still appears there.
    pub snippet: &'static str,
}

/// Every crate in the workspace, in sidebar order. Digit keys 1 to 7 follow this order.
pub const CRATES: [CrateInfo; 7] = [
    CrateInfo {
        name: "rachis",
        section: "Start",
        summary: "One dependency for the whole toolkit, with each part behind a feature.",
        about: "rachis is the umbrella crate. It re-exports the other crates under one name, so an app depends on `rachis` and turns on only the parts it uses. Nothing is on by default. Choose a framework with `actix` or `axum`, then add what you need.",
        use_when: "You want several parts of rachis and would rather add one crate than many.",
        features: &[
            ("axum", "rachis::api and rachis::http for axum"),
            ("actix", "rachis::api and rachis::http for actix-web"),
            ("full", "api, http, crypto, ratelimit and providers, with no framework and no database driver"),
            ("crypto", "rachis::crypto: password hashing and random tokens"),
            ("pg", "Background jobs and idempotency keys. Not part of full, because it brings a database driver"),
            ("providers", "rachis::providers: the provider traits and their development versions"),
        ],
        depends_on: &[
            "rachis-api",
            "rachis-http",
            "rachis-crypto",
            "rachis-ratelimit",
            "rachis-providers",
            "rachis-pg",
        ],
        snippet_title: "A route that returns a JSON error, with the crate imported from the umbrella",
        snippet: r#"async fn show_student(id: web::Path<u32>) -> Result<ApiEnvelope<String>, ApiError> {
    if *id != 1 {
        return Err(ApiError::not_found_with_code("No such student.", "STUDENT_NOT_FOUND"));
    }
    return Ok(ApiEnvelope::ok("Student found.", "Ada".to_string()));
}"#,
    },
    CrateInfo {
        name: "rachis-api",
        section: "Web",
        summary: "One error shape, one success shape, and cursor pages.",
        about: "Every response from a rachis app has the same shape. Errors carry a message and a code that clients can act on. Success responses wrap the data in an envelope, and lists come back as cursor pages, so a client always knows how to ask for the next one. The types work straight from actix-web and axum handlers, with no adapter to write.",
        use_when: "Every backend. Use it first, so each service answers in the same shape.",
        features: &[
            ("axum", "IntoResponse for all the response types"),
            ("actix", "ResponseError for ApiError, and Responder for the success and redirect types"),
            ("sqlx", "The right status for each sqlx error, so ? works on them, plus DbError and DbResultExt"),
            ("argon2", "A 500 for argon2 errors, so ? works on them"),
            ("jwt", "A 500 for jsonwebtoken errors, so ? works on them"),
            ("openapi", "utoipa::ToSchema on the response and page types"),
        ],
        depends_on: &[],
        snippet_title: "A handler that validates a form and returns 201 with a Location header",
        snippet: r#"async fn create_student(body: web::Json<NewStudent>) -> Result<ApiResponse<Student>, ApiError> {
    if body.name.trim().is_empty() {
        return Err(ApiError::validation("Check the form.", [("name", "Enter a name.")]));
    }
    let student = Student { id: 2, name: body.into_inner().name };
    return Ok(ApiResponse::created("Student created.", student).location("/students/2"));
}"#,
    },
    CrateInfo {
        name: "rachis-http",
        section: "Web",
        summary: "Request ids, logging, CORS, timeouts, body limits and security headers.",
        about: "rachis-http wraps your app in the protections every backend needs. Each request gets an id and a log span, CORS allows only the origins you list, slow requests time out, and oversized bodies are refused. Responses carry security headers unless a handler sets its own. Describe the limits once in an `HttpConfig`, then wrap the app with `apply` for axum or `protect` for actix-web.",
        use_when: "You want the standard protections without writing them again in each service.",
        features: &[
            ("axum", "apply, cookie helpers, and the ClientIp and ClientType extractors"),
            ("actix", "protect, extractors, cookie helpers, and ClientIp and ClientType as handler arguments"),
            ("server", "init_tracing and shutdown_signal, plus serve and serve_until with axum"),
        ],
        depends_on: &["rachis-api"],
        snippet_title: "Handlers and routes. The limits go in HttpConfig, not in the handlers",
        snippet: r#"async fn show_address(ip: ClientIp) -> String {
    return ip.0;
}

async fn receive_scan(scan: web::Bytes) -> String {
    return scan.len().to_string();
}

fn configure_routes(service: &mut web::ServiceConfig) {
    service.service(web::resource("/address").route(web::get().to(show_address))).service(
        web::scope("/api/v1").service(web::resource("/scans").route(web::post().to(receive_scan))),
    );
}"#,
    },
    CrateInfo {
        name: "rachis-crypto",
        section: "Security",
        summary: "Password hashing, tokens, JWTs, webhook signatures and encryption.",
        about: "Passwords are hashed with Argon2, on tokio's blocking pool, so a slow hash never stalls the server. A missing account takes as long to check as a wrong password, so timing reveals nothing. Optional features add JWTs with key rotation, signed webhooks, authenticator codes, and encryption for secrets stored at rest. Each one is off until you turn it on.",
        use_when: "You store passwords, sign tokens or webhooks, or encrypt secrets at rest.",
        features: &[
            ("api", "This crate's errors as ApiError, so ? works in handlers"),
            ("jwt", "JwtKeys, with key rotation and a refusal for short secrets"),
            ("webhook", "sign_webhook, verify_webhook and plain HMAC checks"),
            ("totp", "TotpSecret and recovery codes"),
            ("seal", "SealKeys, for encrypting stored secrets with a key id"),
        ],
        depends_on: &["rachis-api (with the api feature)"],
        snippet_title: "Check a password, and spend the same time when the account does not exist",
        snippet: r#"async fn password_matches(stored_hash: Option<&str>, password: &str) -> Result<bool, CryptoError> {
    let Some(hash) = stored_hash else {
        // No such account: take as long as a wrong password would, so timing reveals nothing.
        burn_verification_time(password).await;
        return Ok(false);
    };
    return verify_secret(password, hash).await;
}"#,
    },
    CrateInfo {
        name: "rachis-ratelimit",
        section: "Security",
        summary: "Rate limits counted in memory, or shared between servers through Redis.",
        about: "Each limit has a key, such as a caller's address or an email address, a count and a time window. Pick a backend at startup: the in-memory limiter for one process, or Redis so every server shares one count. Call `enforce` with every limit that applies. The first one exceeded stops the request, and with the api feature the client gets a 429 with Retry-After.",
        use_when: "You need to slow down logins, sign-ups or any endpoint that abuse can flood.",
        features: &[
            ("api", "RateLimited as a 429 ApiError with Retry-After, so ? works in handlers"),
            ("redis", "RedisRateLimiter, which shares one count between all your servers"),
        ],
        depends_on: &["rachis-api (with the api feature)"],
        snippet_title: "Limit logins by address and by email at once",
        snippet: r#"async fn check_login_attempts(limiter: &dyn RateLimiter, ip: &str, email: &str) -> Result<(), ApiError> {
    let window = Duration::from_secs(900);
    enforce(
        limiter,
        &[Limit::new(format!("login:ip:{}", ip), 20, window), Limit::new(format!("login:email:{}", email), 5, window)],
    )
    .await?;
    return Ok(());
}"#,
    },
    CrateInfo {
        name: "rachis-pg",
        section: "Data",
        summary: "Background jobs and idempotency keys, stored in Postgres.",
        about: "Save a job in the same transaction as your change, so the job exists only if the change does. A worker claims it and runs your handler outside any transaction. Failures retry with backoff until they succeed, or until they are marked dead after the last attempt. Idempotency keys make a repeated request apply once. There is no extra server to run, because the queue is ordinary Postgres tables. Jobs can also repeat on a schedule, and your app is told when one is given up. Copy `jobs.sql`, `schedules.sql` and `idempotency.sql` into your own migrations.",
        use_when: "Work must run later and survive a restart, or a repeated request must apply once.",
        features: &[
            ("axum", "IdempotencyKey as an axum extractor"),
            ("actix", "IdempotencyKey as an actix-web handler argument"),
        ],
        depends_on: &["rachis-api (with axum or actix)"],
        snippet_title: "Save the change and its job in one transaction",
        snippet: r#"async fn save_scan(pool: &PgPool, scan_id: i64) -> Result<(), Box<dyn std::error::Error>> {
    let mut tx = pool.begin().await?;
    sqlx::query("INSERT INTO scans (id) VALUES ($1)").bind(scan_id).execute(&mut *tx).await?;
    enqueue(&mut tx, "read_scan", &ReadScanJob { scan_id }, JobOptions::default()).await?;
    tx.commit().await?;
    return Ok(());
}"#,
    },
    CrateInfo {
        name: "rachis-providers",
        section: "Data",
        summary: "Email, SMS, payments and file storage, each behind a trait.",
        about: "Handlers depend on a trait such as EmailProvider, never on one company. At startup you pick the real provider, such as Mailtrap, Termii, Paystack or Cloudflare R2, or the Log version for development. Swapping a provider then changes one line, and your handlers stay the same. Errors say whether to try again, and files can be private or public.",
        use_when: "You send mail or SMS, take payments, or store files, and want to change the provider later.",
        features: &[
            ("mailtrap", "MailtrapProvider, an EmailProvider"),
            ("termii", "TermiiProvider, a NotificationProvider for Nigerian numbers"),
            ("paystack", "PaystackProvider, a PaymentProvider"),
            ("r2", "R2Provider, a StorageProvider for Cloudflare R2"),
            ("local", "LocalStorageProvider, a StorageProvider on this machine's disk"),
        ],
        depends_on: &["rachis-crypto (for paystack and local)"],
        snippet_title: "Pick the email provider at startup, then send through the trait",
        snippet: r#"fn choose_email(token: Option<String>, production: bool) -> Result<Arc<dyn EmailProvider>, String> {
    return match token {
        Some(token) => {
            let from = "no-reply@example.com".to_string();
            Ok(Arc::new(MailtrapProvider::new(token, from, "My App".to_string(), None)))
        }
        None if production => Err("an email token is required in production".to_string()),
        None => Ok(Arc::new(LogEmailProvider)),
    };
}"#,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    /// The `crates/` directory of the workspace.
    fn crates_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    fn manifest(name: &str) -> String {
        fs::read_to_string(crates_dir().join(name).join("Cargo.toml")).expect("read manifest")
    }

    fn readme(name: &str) -> String {
        fs::read_to_string(crates_dir().join(name).join("README.md")).expect("read README")
    }

    #[test]
    fn table_lists_every_crate_in_the_workspace() {
        let on_disk: BTreeSet<String> = fs::read_dir(crates_dir())
            .expect("read crates/")
            .filter_map(Result::ok)
            .filter(|entry| entry.path().join("Cargo.toml").exists())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        let listed: BTreeSet<String> = CRATES.iter().map(|c| c.name.to_string()).collect();
        assert_eq!(listed, on_disk, "add or remove the crate in crates.rs");
    }

    #[test]
    fn every_crate_takes_the_workspace_version() {
        for info in &CRATES {
            assert!(
                manifest(info.name).contains("version.workspace = true"),
                "{} must take the workspace version",
                info.name
            );
        }
    }

    #[test]
    fn every_listed_feature_exists_in_its_manifest() {
        for info in &CRATES {
            let text = manifest(info.name);
            for (feature, _) in info.features {
                let declared = text.lines().any(|line| line.trim_start().starts_with(&format!("{feature} =")));
                assert!(declared, "{} has no feature `{feature}`", info.name);
            }
        }
    }

    #[test]
    fn every_snippet_is_copied_verbatim_from_its_readme() {
        for info in &CRATES {
            assert!(
                readme(info.name).contains(info.snippet),
                "{}: the snippet no longer matches its README",
                info.name
            );
        }
    }

    #[test]
    fn every_section_is_one_of_the_four_sidebar_groups() {
        for info in &CRATES {
            assert!(
                ["Start", "Web", "Security", "Data"].contains(&info.section),
                "{} is in an unknown section",
                info.name
            );
        }
    }

    #[test]
    fn every_crate_has_enough_to_read() {
        for info in &CRATES {
            assert!(info.summary.ends_with('.'), "{} summary needs a full stop", info.name);
            assert!(info.about.split_whitespace().count() >= 30, "{} about is too short", info.name);
            assert!(!info.use_when.is_empty(), "{} has no use", info.name);
            assert!(!info.features.is_empty(), "{} lists no features", info.name);
            assert!(info.snippet.lines().count() >= 4, "{} snippet is too short", info.name);
        }
    }
}
