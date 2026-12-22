// === SendReceipt

/// What a provider said about a message it accepted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendReceipt {
    /// The provider's own id for the message, which its delivery reports refer to.
    ///
    /// `None` when the provider gave none. The message was still accepted.
    pub provider_id: Option<String>,
}
