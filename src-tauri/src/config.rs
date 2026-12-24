use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::error::AppError;

/// Per-service persisted configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceInstanceConfig {
    pub version: String,
    pub port: u16,
    pub auto_start: bool,
    #[serde(default)]
    pub extra_args: Vec<String>,
}

/// Top-level portable application configuration (`config/app.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub services: HashMap<String, ServiceInstanceConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut services = HashMap::new();
        services.insert(
            "php".to_string(),
            ServiceInstanceConfig {
                version: "8.3".to_string(),
                port: 8080,
                auto_start: false,
                extra_args: vec![],
            },
        );
        services.insert(
            "mysql".to_string(),
            ServiceInstanceConfig {
                version: "8.0".to_string(),
                port: 3306,
                auto_start: false,
                extra_args: vec![],
            },
        );
        services.insert(
            "postgresql".to_string(),
            ServiceInstanceConfig {
                version: "16".to_string(),
                port: 5432,
                auto_start: false,
                extra_args: vec![],
            },
        );
        services.insert(
            "mongodb".to_string(),
            ServiceInstanceConfig {
                version: "7.0".to_string(),
                port: 27017,
                auto_start: false,
                extra_args: vec![],
            },
        );
        services.insert(
            "redis".to_string(),
            ServiceInstanceConfig {
                version: "7.2".to_string(),
                port: 6379,
                auto_start: false,
                extra_args: vec![],
            },
        );
        Self { services }
    }
}

impl AppConfig {
    pub fn config_file_path(base_dir: &Path) -> PathBuf {
        base_dir.join("config").join("app.toml")
    }

    pub fn load_or_create(base_dir: &Path) -> Result<Self, AppError> {
        let path = Self::config_file_path(base_dir);
        if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            toml::from_str(&content).map_err(|e| AppError::Config(e.to_string()))
        } else {
            let cfg = Self::default();
            cfg.save(base_dir)?;
            Ok(cfg)
        }
    }

    pub fn save(&self, base_dir: &Path) -> Result<(), AppError> {
        let path = Self::config_file_path(base_dir);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let serialized =
            toml::to_string_pretty(self).map_err(|e| AppError::Config(e.to_string()))?;
        std::fs::write(path, serialized)?;
        Ok(())
    }
}
