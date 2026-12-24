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
        cfg: &ServiceInstanceConfig,
    ) -> Result<(), AppError> {
        let data_dir = base_dir.join("data").join("postgresql");
        tokio::fs::create_dir_all(&data_dir).await?;

        // Auto-initialize PostgreSQL cluster on first run if `PG_VERSION` is missing.
        if !data_dir.join("PG_VERSION").exists() {
            let initdb = base_dir
                .join("bin")
                .join("postgresql")
                .join(&cfg.version)
                .join("bin")
                .join(exe_name("initdb"));
            if initdb.exists() {
                let mut cmd = tokio::process::Command::new(initdb);
                cmd.args([
                    "-D",
                    &data_dir.to_string_lossy(),
                    "-U",
                    "postgres",
                    "-A",
                    "trust",
                    "-E",
                    "UTF8",
                ]);
                #[cfg(windows)]
                cmd.creation_flags(0x0800_0000);
                let status = cmd.status().await?;
                if !status.success() {
                    return Err(AppError::Config("PostgreSQL initdb thất bại".to_string()));
                }
            }
        }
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
