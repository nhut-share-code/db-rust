use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::core::port::{is_port_available, suggest_available_port};
use crate::core::process::{LogEntry, ProcessManager};
use crate::core::traits::ServiceRuntimeInfo;
use crate::error::AppError;
use crate::utils::downloader::{
    download_and_extract_service, ensure_admin_ui_and_open, install_local_zip_service,
    resolve_latest_download_url, ResolvedDownload,
};
use crate::utils::shell::open_quick_shell;

pub type SharedManager = Arc<ProcessManager>;

#[tauri::command]
pub async fn list_services(manager: State<'_, SharedManager>) -> Result<Vec<ServiceRuntimeInfo>, AppError> {
    Ok(manager.list_services().await)
}

#[tauri::command]
pub async fn start_service(
    manager: State<'_, SharedManager>,
    service_id: String,
) -> Result<ServiceRuntimeInfo, AppError> {
    manager.start_service(&service_id).await
}

#[tauri::command]
pub async fn stop_service(
    manager: State<'_, SharedManager>,
    service_id: String,
) -> Result<ServiceRuntimeInfo, AppError> {
    manager.stop_service(&service_id).await
}

#[tauri::command]
pub async fn restart_service(
    manager: State<'_, SharedManager>,
    service_id: String,
) -> Result<ServiceRuntimeInfo, AppError> {
    manager.restart_service(&service_id).await
}

#[tauri::command]
pub async fn start_all_services(manager: State<'_, SharedManager>) -> Result<Vec<ServiceRuntimeInfo>, AppError> {
    let results = manager.start_all().await;
    for res in results {
        if let Err(e) = res {
            tracing::warn!("start_all_services partial error: {}", e);
        }
    }
    Ok(manager.list_services().await)
}

#[tauri::command]
pub async fn stop_all_services(manager: State<'_, SharedManager>) -> Result<Vec<ServiceRuntimeInfo>, AppError> {
    manager.stop_all().await;
    Ok(manager.list_services().await)
}

#[tauri::command]
pub async fn check_port(port: u16) -> Result<Option<u16>, AppError> {
    if is_port_available(port) {
        Ok(None)
    } else {
        Ok(suggest_available_port(port + 1))
    }
}

#[tauri::command]
pub async fn update_service_port(
    manager: State<'_, SharedManager>,
    service_id: String,
    port: u16,
) -> Result<(), AppError> {
    manager.update_port(&service_id, port).await
}

#[tauri::command]
pub async fn update_service_version(
    manager: State<'_, SharedManager>,
    service_id: String,
    version: String,
) -> Result<(), AppError> {
    manager.update_version(&service_id, version).await
}

#[tauri::command]
pub async fn get_service_logs(
    manager: State<'_, SharedManager>,
    service_id: String,
) -> Result<Vec<LogEntry>, AppError> {
    Ok(manager.get_logs(&service_id).await)
}

#[tauri::command]
pub async fn open_service_config(
    manager: State<'_, SharedManager>,
    service_id: String,
) -> Result<(), AppError> {
    let path = manager.get_config_path(&service_id).await?;
    open::that(path).map_err(|e| AppError::Config(e.to_string()))
}

#[tauri::command]
pub async fn launch_quick_shell(manager: State<'_, SharedManager>) -> Result<(), AppError> {
    let bin_dirs = manager.get_all_bin_dirs().await;
    open_quick_shell(manager.base_dir(), &bin_dirs)
}

#[tauri::command]
pub async fn get_default_download_url(service_id: String) -> Result<ResolvedDownload, AppError> {
    resolve_latest_download_url(&service_id).await
}

#[tauri::command]
pub async fn download_service(
    app: AppHandle,
    manager: State<'_, SharedManager>,
    service_id: String,
    version: String,
    url: Option<String>,
) -> Result<(), AppError> {
    let (resolved_ver, target_url) = match url.filter(|u| !u.trim().is_empty()) {
        Some(u) => (version, u),
        None => {
            let res = resolve_latest_download_url(&service_id).await?;
            (res.version, res.url)
        }
    };

    download_and_extract_service(
        &app,
        manager.base_dir(),
        &service_id,
        &resolved_ver,
        &target_url,
    )
    .await?;
    manager.update_version(&service_id, resolved_ver).await?;
    Ok(())
}

#[tauri::command]
pub async fn open_admin_ui(
    app: AppHandle,
    manager: State<'_, SharedManager>,
    tool: String,
    db_port: Option<u16>,
) -> Result<(), AppError> {
    let php_info = manager.get_service_info("php").await?;
    let port = match db_port {
        Some(p) => p,
        None => match tool.as_str() {
            "adminer" | "pgadmin" => manager.get_service_info("postgresql").await.map(|i| i.port).unwrap_or(5432),
            "compass" => manager.get_service_info("mongodb").await.map(|i| i.port).unwrap_or(27017),
            _ => manager.get_service_info("mysql").await.map(|i| i.port).unwrap_or(3306),
        },
    };
    ensure_admin_ui_and_open(&app, manager.base_dir(), &php_info.version, &tool, port).await
}

#[tauri::command]
pub async fn redis_exec(
    manager: State<'_, SharedManager>,
    command: String,
) -> Result<String, AppError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let port = manager.get_service_info("redis").await?.port;
    let mut stream = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        tokio::net::TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .map_err(|_| AppError::Config(format!("Timeout kết nối Redis tại 127.0.0.1:{port}")))?
    .map_err(|e| AppError::Config(format!("Không kết nối được Redis (hãy Start Redis trước): {e}")))?;

    let line = format!("{}\r\n", command.trim());
    stream.write_all(line.as_bytes()).await?;

    let mut buf = vec![0u8; 8192];
    let n = tokio::time::timeout(std::time::Duration::from_secs(2), stream.read(&mut buf))
        .await
        .map_err(|_| AppError::Config("Timeout đọc phản hồi Redis".to_string()))??;
    Ok(String::from_utf8_lossy(&buf[..n]).to_string())
}

#[tauri::command]
pub async fn install_service_from_zip(
    manager: State<'_, SharedManager>,
    service_id: String,
    version: String,
    zip_path: String,
) -> Result<(), AppError> {
    let path = std::path::PathBuf::from(zip_path.trim().trim_matches('"'));
    install_local_zip_service(manager.base_dir(), &service_id, &version, &path).await?;
    manager.update_version(&service_id, version).await?;
    Ok(())
}
