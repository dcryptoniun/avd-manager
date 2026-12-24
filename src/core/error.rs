use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Android SDK path is not configured or does not exist: {0}")]
    InvalidSdkPath(String),

    #[error("Required SDK tool '{0}' was not found")]
    ToolNotFound(String),

    #[error("Invalid AVD name '{0}': {1}")]
    InvalidName(String, String),

    #[error("AVD '{0}' is currently running. Stop it before performing this operation.")]
    AvdRunning(String),

    #[error("AVD configuration not found for '{0}' at {1}")]
    ConfigNotFound(String, String),

    #[error("Failed to spawn '{command}': {source}")]
    ProcessSpawn {
        command: String,
        #[source]
        source: std::io::Error,
    },

    #[error("'{command}' failed (exit {code:?}): {details}")]
    CommandFailed {
        command: String,
        code: Option<i32>,
        details: String,
    },

    #[error("Operation was cancelled")]
    Cancelled,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Failed to parse output: {0}")]
    Parse(String),

    #[error("Network error: {0}")]
    Network(String),
}
