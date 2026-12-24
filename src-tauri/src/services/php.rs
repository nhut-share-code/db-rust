use async_trait::async_trait;
use std::path::{Path, PathBuf};

use crate::config::ServiceInstanceConfig;
use crate::core::traits::{exe_name, ManagedService, ServiceCategory};
use crate::error::AppError;

/// PHP service running via built-in FastCGI (`php-cgi -b 127.0.0.1:<port>`).
pub struct PhpService;

#[async_trait]
impl ManagedService for PhpService {
    fn id(&self) -> &'static str {
        "php"
    }

    fn display_name(&self) -> &'static str {
        "PHP (FastCGI)"
    }

    fn category(&self) -> ServiceCategory {
        ServiceCategory::WebRuntime
    }

    fn default_port(&self) -> u16 {
        9000
    }

    fn executable_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir
            .join("bin")
            .join("php")
            .join(version)
            .join(exe_name("php-cgi"))
    }

    fn config_path(&self, base_dir: &Path, version: &str) -> PathBuf {
        base_dir.join("bin").join("php").join(version).join("php.ini")
    }

    fn build_command_args(
        &self,
        base_dir: &Path,
        cfg: &ServiceInstanceConfig,
    ) -> Result<Vec<String>, AppError> {
        let ini_path = self.config_path(base_dir, &cfg.version);
        let mut args = vec![
            "-b".to_string(),
            format!("127.0.0.1:{}", cfg.port),
            "-c".to_string(),
            ini_path.to_string_lossy().to_string(),
        ];
        args.extend(cfg.extra_args.clone());
        Ok(args)
    }

    fn env_vars(&self, _base_dir: &Path, _cfg: &ServiceInstanceConfig) -> Vec<(String, String)> {
        vec![("PHP_FCGI_MAX_REQUESTS".to_string(), "0".to_string())]
    }
}
