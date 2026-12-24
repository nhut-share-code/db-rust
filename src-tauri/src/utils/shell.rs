use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::AppError;

/// Opens a new terminal window with `PATH` prepended with all active portable service `bin` directories.
pub fn open_quick_shell(base_dir: &Path, bin_dirs: &[PathBuf]) -> Result<(), AppError> {
    let current_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<PathBuf> = bin_dirs.to_vec();
    paths.extend(std::env::split_paths(&current_path));
    let joined_path =
        std::env::join_paths(paths).map_err(|e| AppError::Config(e.to_string()))?;

    #[cfg(windows)]
    {
        Command::new("cmd")
            .args(["/C", "start", "powershell.exe", "-NoExit"])
            .current_dir(base_dir)
            .env("PATH", &joined_path)
            .spawn()?;
    }

    #[cfg(not(windows))]
    {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Command::new(shell)
            .current_dir(base_dir)
            .env("PATH", &joined_path)
            .spawn()?;
    }

    Ok(())
}
