//! Bounded JSONL sidecar over code-outline's existing application APIs.

mod checks;
mod protocol;
mod service;
mod workspace;

pub use protocol::{MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, PROTOCOL_VERSION};
pub use service::Service;
