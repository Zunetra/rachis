//! actix-web adapter: the middleware, the extractors and the header helpers.
//!
//! ```ignore
//! App::new()
//!     .app_data(web::Data::new(state.clone()))
//!     .configure(extractors(&config))
//!     .configure(configure_routes)
//!     .wrap(protect(&config))
//! ```
//!
//! actix's `HttpServer` already finishes running requests on SIGINT and SIGTERM, so there is no `serve` here.

mod cors;
mod extractors;
mod headers;
mod payload;
mod protect;

pub use extractors::extractors;
pub use headers::{clear_cookie, read_cookie, set_cookie, user_agent};
pub use protect::{Protect, ProtectService, protect};
