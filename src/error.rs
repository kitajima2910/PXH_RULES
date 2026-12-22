use std::fmt;

#[derive(Debug)]
pub enum PxhError {
    Io(std::io::Error),
    Json(serde_json::Error),
    Config(String),
    Validation(String),
    UnknownAgent(String),
    /// Lệnh chạy đúng nhưng check FAIL: in kết quả ra stdout và thoát mã khác 0.
    CheckFailed(String),
}

pub type Result<T> = std::result::Result<T, PxhError>;

impl fmt::Display for PxhError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PxhError::Io(err) => write!(f, "IO error: {err}"),
            PxhError::Json(err) => write!(f, "JSON parse error: {err}"),
            PxhError::Config(msg) => write!(f, "Configuration error: {msg}"),
            PxhError::Validation(msg) => write!(f, "Validation error: {msg}"),
            PxhError::CheckFailed(out) => write!(f, "{out}"),
            PxhError::UnknownAgent(agent) => write!(f, "Unknown agent adapter: {agent}"),
        }
    }
}

impl std::error::Error for PxhError {}

impl From<std::io::Error> for PxhError {
    fn from(err: std::io::Error) -> Self {
        PxhError::Io(err)
    }
}

impl From<serde_json::Error> for PxhError {
    fn from(err: serde_json::Error) -> Self {
        PxhError::Json(err)
    }
}
