use std::pin::Pin;
use std::task::{Context, Poll};

use actix_web::dev::Payload;
use actix_web::error::PayloadError;
use actix_web::web::Bytes;
use futures_core::Stream;

// === LimitedPayload

/// A request body that fails once more than `max_bytes` have arrived, for bodies that declare no length.
struct LimitedPayload {
    inner: Payload,
    remaining: usize,
}

/// Wraps a request body so that reading past `max_bytes` is a 413.
pub(super) fn limit_payload(inner: Payload, max_bytes: usize) -> Payload {
    return Payload::Stream { payload: Box::pin(LimitedPayload { inner, remaining: max_bytes }) };
}

impl Stream for LimitedPayload {
    type Item = Result<Bytes, PayloadError>;

    fn poll_next(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let this = self.get_mut();
        let chunk = match Pin::new(&mut this.inner).poll_next(context) {
            Poll::Ready(Some(Ok(chunk))) => chunk,
            other => return other,
        };
        if chunk.len() > this.remaining {
            this.inner = Payload::None;
            return Poll::Ready(Some(Err(PayloadError::Overflow)));
        }
        this.remaining -= chunk.len();
        return Poll::Ready(Some(Ok(chunk)));
    }
}
