use std::time::Duration;

// === ProviderError

/// Why a provider call failed, sorted by what to do next.
///
/// The text is for logs. It can hold the provider's own words, so never show it to a customer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ProviderError {
    /// The provider refused this request, such as a wrong address. Sending it again will not help.
    #[error("the provider refused the request: {0}")]
    Rejected(String),
    /// The provider did nothing because it was busy or unreachable. Safe to send again.
    #[error("the provider is unavailable for now: {detail}")]
    Temporary {
        /// What happened.
        detail: String,
        /// How long the provider asked callers to wait, when it said.
        retry_after: Option<Duration>,
    },
    /// The provider refused this app's account, such as a wrong key or an unpaid balance.
    #[error("the provider refused this app's account: {0}")]
    Credentials(String),
    /// The provider may or may not have done the work, such as after a timeout.
    ///
    /// Sending it again can do it twice. Before repeating anything that moves money, find out what happened.
    #[error("the provider's outcome is unknown: {0}")]
    Unknown(String),
}

impl ProviderError {
    /// A [`Temporary`](ProviderError::Temporary) failure with no wait given.
    pub fn temporary(detail: impl Into<String>) -> Self {
        return ProviderError::Temporary { detail: detail.into(), retry_after: None };
    }
}
