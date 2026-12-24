use serde::Serialize;
use thiserror::Error;

/// Unified application error type serializable across Tauri IPC.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Service '{0}' not found")]
    ServiceNotFound(String),

    #[error("Service '{0}' is already running (PID: {1})")]
    AlreadyRunning(String, u32),

    #[error("Service '{0}' is not running")]
    NotRunning(String),

    #[error("Port {port} is already in use (required by {service})")]
    PortInUse { service: String, port: u16 },

    #[error("Executable not found at: {0}")]
    ExecutableNotFound(String),

    #[error("Failed to spawn process for '{service}': {reason}")]
    SpawnFailed { service: String, reason: String },

    #[error("Failed to stop process for '{service}': {reason}")]
    StopFailed { service: String, reason: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
