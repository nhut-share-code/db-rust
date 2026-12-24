use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::error::AppError;

/// Logical category of a managed service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceCategory {
    WebRuntime,
    RelationalDb,
    NoSqlDb,
}

/// Live runtime state of a managed service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum ServiceStatus {
    Running,
    Stopped,
    Error(String),
}

/// Snapshot of a service's status and resource usage sent to the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceRuntimeInfo {
    pub id: String,
    pub display_name: String,
    pub category: ServiceCategory,
    pub status: ServiceStatus,
    pub version: String,
    pub port: u16,
    pub pid: Option<u32>,
    pub cpu_usage: f32,
    pub memory_bytes: u64,
    pub config_path: String,
    pub installed: bool,
}

/// Core extensibility trait: implement this for any new SQL, NoSQL, or Web service
/// without modifying `ProcessManager` or Tauri command handlers.
#[async_trait]
pub trait ManagedService: Send + Sync {
    /// Unique lowercase identifier (e.g. `"mysql"`, `"redis"`).
    fn id(&self) -> &'static str;

    /// Human-readable name for UI & Tray menus.
    fn display_name(&self) -> &'static str;

    /// Service category (Web, Relational DB, NoSQL DB).
    fn category(&self) -> ServiceCategory;

    /// Default TCP port for this service.
    fn default_port(&self) -> u16;

    /// Path to the main executable inside `bin/<service>/<version>/`.
    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf;

    /// Directory to add to `PATH` for Quick Shell (usually `executable_path.parent()`).
    fn bin_dir(&self, base_dir: &Path, version: &str) -> PathBuf {
        self.executable_path(base_dir, version)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| base_dir.join("bin").join(self.id()).join(version))
    }

    /// Path to the service's primary config file (e.g., `php.ini`, `my.ini`).
    fn config_path(&self, base_dir: &Path, version: &str) -> PathBuf;

    /// Prepare data/log directories or config templates before spawning.
    async fn pre_start_hook(
        &self,
        _base_dir: &Path,
        _cfg: &ServiceInstanceConfig,
    ) -> Result<(), AppError> {
        Ok(())
    }

    /// Build CLI arguments passed to `executable_path`.
    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError>;

    /// Optional environment variables injected into the child process.
    fn env_vars(&self, _base_dir: &Path, _cfg: &ServiceInstanceConfig) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Optional graceful shutdown command (e.g., `mysqladmin shutdown`, `pg_ctl stop`).
    /// If `None` or if the command fails, `ProcessManager` falls back to OS process termination.
    fn graceful_stop_command(
        &self,
        _base_dir: &Path,
        _cfg: &ServiceInstanceConfig,
    ) -> Option<(PathBuf, Vec<String>)> {
        None
    }
}

/// Helper to resolve platform-specific executable extension.
pub fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_string()
    }
}
