use async_trait::async_trait;
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::core::traits::{exe_name, ManagedService, ServiceCategory};
use crate::error::AppError;

pub struct MongodbService;

#[async_trait]
impl ManagedService for MongodbService {
    fn id(&self) -> &'static str {
        "mongodb"
    }

    fn display_name(&self) -> &'static str {
        "MongoDB"
    }

    fn category(&self) -> ServiceCategory {
        ServiceCategory::NoSqlDb
    }

    fn default_port(&self) -> u16 {
        27017
    }

    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("mongodb")
            .join(version)
            .join("bin")
            .join(exe_name("mongod"))
    }

    fn config_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("mongodb")
            .join(version)
            .join("mongod.conf")
    }

    async fn pre_start_hook(
        &self,
        base_dir: &Path,
        _cfg: &ServiceInstanceConfig,
    ) -> Result<(), AppError> {
        tokio::fs::create_dir_all(base_dir.join("data").join("mongodb")).await?;
        Ok(())
    }

    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError> {
        let db_path = base_dir.join("data").join("mongodb");
        let mut args = vec![
            "--dbpath".to_string(),
            db_path.to_string_lossy().to_string(),
            "--port".to_string(),
            cfg.port.to_string(),
            "--bind_ip".to_string(),
            "127.0.0.1".to_string(),
        ];
        args.extend(cfg.extra_args.clone());
        Ok(args)
    }
}
