use async_trait::async_trait;
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::core::traits::{exe_name, ManagedService, ServiceCategory};
use crate::error::AppError;

pub struct PostgresService;

#[async_trait]
impl ManagedService for PostgresService {
    fn id(&self) -> &'static str {
        "postgresql"
    }

    fn display_name(&self) -> &'static str {
        "PostgreSQL"
    }

    fn category(&self) -> ServiceCategory {
        ServiceCategory::RelationalDb
    }

    fn default_port(&self) -> u16 {
        5432
    }

    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("postgresql")
            .join(version)
            .join("bin")
            .join(exe_name("postgres"))
    }

    fn config_path(&self, base_dir: &Path, _version: &str) -> PathBuf {
        base_dir
            .join("data")
            .join("postgresql")
            .join("postgresql.conf")
    }

    async fn pre_start_hook(
        &self,
        base_dir: &Path,
        _cfg: &ServiceInstanceConfig,
    ) -> Result<(), AppError> {
        tokio::fs::create_dir_all(base_dir.join("data").join("postgresql")).await?;
        Ok(())
    }

    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError> {
        let data_dir = base_dir.join("data").join("postgresql");
        let mut args = vec![
            "-D".to_string(),
            data_dir.to_string_lossy().to_string(),
            "-p".to_string(),
            cfg.port.to_string(),
        ];
        args.extend(cfg.extra_args.clone());
        Ok(args)
    }

    fn graceful_stop_command(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Option<(PathBuf, Vec<String>)> {
        let pg_ctl = base_dir
            .join("bin")
            .join("postgresql")
            .join(&cfg.version)
            .join("bin")
            .join(exe_name("pg_ctl"));
        if pg_ctl.exists() {
            let data_dir = base_dir.join("data").join("postgresql");
            Some((
                pg_ctl,
                vec![
                    "stop".to_string(),
                    "-D".to_string(),
                    data_dir.to_string_lossy().to_string(),
                    "-m".to_string(),
                    "fast".to_string(),
                ],
            ))
        } else {
            None
        }
    }
}
