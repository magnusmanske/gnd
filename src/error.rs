use crate::GndId;

/// Errors returned by this crate.
#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The supplied string is not a valid GND ID or GND URI.
    #[error("invalid GND ID: {0}")]
    InvalidId(String),

    /// The record does not exist (or, on lobid, its error page was served as 500).
    #[error("GND record not found: {0}")]
    NotFound(GndId),

    /// The requested operation is not available for the configured backend.
    #[error("unsupported operation: {0}")]
    Unsupported(&'static str),

    /// A transport-level HTTP error.
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

    /// The server answered with an unexpected status code.
    #[error("unexpected HTTP status: {0}")]
    Status(reqwest::StatusCode),

    /// `get` followed more redirects than allowed.
    #[error("too many redirects while resolving {0}")]
    TooManyRedirects(GndId),

    /// A redirect pointed outside the configured backend host.
    #[error("refusing redirect: {0}")]
    Redirect(String),

    /// The JSON payload could not be deserialised.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// The Turtle payload could not be parsed.
    #[cfg(feature = "dnb")]
    #[error("RDF error: {0}")]
    Rdf(String),

    /// A payload was syntactically valid but violated a domain invariant.
    #[error("could not parse record: {0}")]
    Parse(String),
}
