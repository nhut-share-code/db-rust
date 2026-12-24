use async_trait::async_trait;
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::core::traits::{exe_name, ManagedService, ServiceCategory};
use crate::error::AppError;

pub struct RedisService;

#[async_trait]
impl ManagedService for RedisService {
    fn id(&self) -> &'static str {
        "redis"
    }

    fn display_name(&self) -> &'static str {
        "Redis"
    }

    fn category(&self) -> ServiceCategory {
        ServiceCategory::NoSqlDb
    }

    fn default_port(&self) -> u16 {
        6379
    }

    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("redis")
            .join(version)
            .join(exe_name("redis-server"))
    }

    fn config_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("redis")
            .join(version)
            .join("redis.conf")
    }

    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError> {
        let conf_path = self.config_path(base_dir, &cfg.version);
        let mut args = Vec::new();
        if conf_path.exists() {
            args.push(conf_path.to_string_lossy().to_string());
        }
        args.push("--port".to_string());
        args.push(cfg.port.to_string());
        args.extend(cfg.extra_args.clone());
        Ok(args)
    }

    fn graceful_stop_command(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Option<(PathBuf, Vec<String>)> {
        let cli = base_dir
            .join("bin")
            .join("redis")
            .join(&cfg.version)
            .join(exe_name("redis-cli"));
        if cli.exists() {
            Some((
                cli,
                vec![
                    "-p".to_string(),
                    cfg.port.to_string(),
                    "shutdown".to_string(),
                ],
            ))
        } else {
            None
        }
    }
}
