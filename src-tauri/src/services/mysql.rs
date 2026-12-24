use async_trait::async_trait;
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::core::traits::{exe_name, ManagedService, ServiceCategory};
use crate::error::AppError;

pub struct MysqlService;

#[async_trait]
impl ManagedService for MysqlService {
    fn id(&self) -> &'static str {
        "mysql"
    }

    fn display_name(&self) -> &'static str {
        "MySQL"
    }

    fn category(&self) -> ServiceCategory {
        ServiceCategory::RelationalDb
    }

    fn default_port(&self) -> u16 {
        3306
    }

    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("mysql")
            .join(version)
            .join("bin")
            .join(exe_name("mysqld"))
    }

    fn config_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("mysql")
            .join(version)
            .join("my.ini")
    }

    async fn pre_start_hook(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<(), AppError> {
        let data_dir = base_dir.join("data").join("mysql");
        tokio::fs::create_dir_all(&data_dir).await?;

        // Auto-initialize MySQL data directory on first run if `mysql` system schema is missing.
        if !data_dir.join("mysql").exists() {
            let mysqld = self.executable_path(base_dir, &cfg.version);
            let mut cmd = tokio::process::Command::new(mysqld);
            cmd.args([
                "--initialize-insecure",
                &format!("--datadir={}", data_dir.to_string_lossy()),
            ]);
            #[cfg(windows)]
            cmd.creation_flags(0x0800_0000);
            let status = cmd.status().await?;
            if !status.success() {
                return Err(AppError::Config(
                    "MySQL --initialize-insecure thất bại".to_string(),
                ));
            }
        }
        Ok(())
    }

    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError> {
        let ini_path = self.config_path(base_dir, &cfg.version);
        let data_dir = base_dir.join("data").join("mysql");
        let mut args = vec![
            format!("--defaults-file={}", ini_path.to_string_lossy()),
            format!("--port={}", cfg.port),
            format!("--datadir={}", data_dir.to_string_lossy()),
            "--console".to_string(),
        ];
        args.extend(cfg.extra_args.clone());
        Ok(args)
    }

    fn graceful_stop_command(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Option<(PathBuf, Vec<String>)> {
        let admin = base_dir
            .join("bin")
            .join("mysql")
            .join(&cfg.version)
            .join("bin")
            .join(exe_name("mysqladmin"));
        if admin.exists() {
            Some((
                admin,
                vec![
                    "-u".to_string(),
                    "root".to_string(),
                    format!("--port={}", cfg.port),
                    "shutdown".to_string(),
                ],
            ))
        } else {
            None
        }
    }
}
