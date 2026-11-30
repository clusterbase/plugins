/// Validation errors omit submitted values because malformed inputs may contain secrets.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid plugin JSON at line {line}, column {column}")]
    Json { line: usize, column: usize },
    #[error("invalid plugin field `{field}`: {reason}")]
    Invalid {
        field: &'static str,
        reason: &'static str,
    },
    #[error("package filesystem operation failed")]
    Io(#[from] std::io::Error),
    #[error("package contains a symlink or unsupported filesystem entry")]
    UnsupportedFile,
    #[error("package exceeds resource limits")]
    ResourceLimit,
    #[error("invalid import: {0}")]
    Import(&'static str),
    #[error("Git acquisition failed (source details omitted)")]
    Git,
    #[error("Git acquisition timed out")]
    GitTimeout,
    #[error("existing revision differs from its expected content or provenance")]
    RevisionConflict,
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json {
            line: error.line(),
            column: error.column(),
        }
    }
}
