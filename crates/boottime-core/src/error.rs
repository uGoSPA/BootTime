use thiserror::Error;

/// Errors produced by OS-agnostic BootTime parsing, modeling, and host adapters.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("failed to parse event XML: {0}")]
    XmlParse(String),

    #[error("missing required event field `{0}`")]
    MissingField(String),

    #[error("invalid value `{value}` for field `{field}`")]
    InvalidField { field: String, value: String },

    #[error("invalid timestamp `{0}`")]
    InvalidTimestamp(String),

    #[error("unsupported or unexpected event id `{0}`")]
    UnsupportedEvent(u32),

    #[error("access denied: {0}")]
    AccessDenied(String),

    #[error("item not found: {0}")]
    NotFound(String),

    #[error("operation unsupported: {0}")]
    Unsupported(String),

    #[error("host error: {0}")]
    Host(String),
}
