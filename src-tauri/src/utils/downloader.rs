use futures_util::StreamExt;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub service_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub stage: String,
    pub message: String,
}

/// Returns a sensible default Windows x64 portable `.zip` URL for each built-in service.
pub fn default_download_url(service_id: &str) -> Option<&'static str> {
    match service_id {
        "php" => Some("https://windows.php.net/downloads/releases/latest/php-8.3-nts-Win32-vs16-x64-latest.zip"),
        "mysql" => Some("https://dev.mysql.com/get/Downloads/MySQL-8.0/mysql-8.0.40-winx64.zip"),
        "postgresql" => Some("https://get.enterprisedb.com/postgresql/postgresql-16.6-1-windows-x64-binaries.zip"),
        "mongodb" => Some("https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-7.0.15.zip"),
        "redis" => Some("https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip"),
        _ => None,
    }
}

fn emit_progress(
    app: &AppHandle,
    service_id: &str,
    downloaded_bytes: u64,
    total_bytes: Option<u64>,
    stage: &str,
    message: impl Into<String>,
) {
    let _ = app.emit(
        "download-progress",
        DownloadProgress {
            service_id: service_id.to_string(),
            downloaded_bytes,
            total_bytes,
            stage: stage.to_string(),
            message: message.into(),
        },
    );
}

/// Downloads a portable `.zip` archive and extracts it into `bin/<service_id>/<version>/`.
pub async fn download_and_extract_service(
    app: &AppHandle,
    base_dir: &Path,
    service_id: &str,
    version: &str,
    url: &str,
) -> Result<PathBuf, AppError> {
    let target_dir = base_dir.join("bin").join(service_id).join(version);
    let tmp_dir = base_dir.join("bin").join(".tmp");
    tokio::fs::create_dir_all(&tmp_dir).await?;
    let zip_path = tmp_dir.join(format!("{}-{}.zip", service_id, version));

    emit_progress(app, service_id, 0, None, "downloading", format!("Đang kết nối tới {}", url));

    let client = reqwest::Client::builder()
        .user_agent("DB-RUST/0.1")
        .build()
        .map_err(|e| AppError::Config(format!("HTTP client error: {e}")))?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Config(format!("Tải xuống thất bại: {e}")))?;

    if !response.status().is_success() {
        return Err(AppError::Config(format!(
            "Server trả về mã lỗi HTTP {}",
            response.status()
        )));
    }

    let total_bytes = response.content_length();
    let mut file = File::create(&zip_path)?;
    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_emit: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| AppError::Config(format!("Lỗi đọc stream: {e}")))?;
        file.write_all(&bytes)?;
        downloaded += bytes.len() as u64;

        // Throttle UI events (~256 KB) to avoid flooding IPC.
        if downloaded - last_emit >= 262_144 || total_bytes == Some(downloaded) {
            last_emit = downloaded;
            emit_progress(
                app,
                service_id,
                downloaded,
                total_bytes,
                "downloading",
                format!("Đang tải {}...", service_id),
            );
        }
    }
    drop(file);

    emit_progress(
        app,
        service_id,
        downloaded,
        total_bytes,
        "extracting",
        "Đang giải nén gói portable...",
    );

    let zip_clone = zip_path.clone();
    let target_clone = target_dir.clone();
    let svc_clone = service_id.to_string();

    tokio::task::spawn_blocking(move || extract_zip_portable(&zip_clone, &target_clone, &svc_clone))
        .await
        .map_err(|e| AppError::Config(format!("Extract task panic: {e}")))??;

    let _ = tokio::fs::remove_file(&zip_path).await;

    emit_progress(
        app,
        service_id,
        downloaded,
        total_bytes,
        "done",
        format!("Đã cài đặt {} ({}) thành công!", service_id, version),
    );

    Ok(target_dir)
}

fn extract_zip_portable(zip_path: &Path, target_dir: &Path, service_id: &str) -> Result<(), AppError> {
    if target_dir.exists() {
        fs::remove_dir_all(target_dir)?;
    }
    fs::create_dir_all(target_dir)?;

    let file = File::open(zip_path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| AppError::Config(format!("File ZIP không hợp lệ: {e}")))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| AppError::Config(format!("Lỗi đọc entry ZIP: {e}")))?;

        let Some(rel_path) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = target_dir.join(rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = File::create(&out_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
        }
    }

    // Flatten if the archive has a single wrapper directory (e.g. `mysql-8.0.40-winx64/` or `pgsql/`).
    flatten_single_subdir(target_dir)?;

    // Ensure default config files exist if template files are shipped.
    prepare_default_configs(target_dir, service_id)?;

    Ok(())
}

fn flatten_single_subdir(dir: &Path) -> Result<(), AppError> {
    let entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();

    if entries.len() == 1 && entries[0].is_dir() {
        let inner = &entries[0];
        for child in fs::read_dir(inner)?.filter_map(|e| e.ok().map(|x| x.path())) {
            if let Some(name) = child.file_name() {
                fs::rename(&child, dir.join(name))?;
            }
        }
        let _ = fs::remove_dir(inner);
    }
    Ok(())
}

fn prepare_default_configs(target_dir: &Path, service_id: &str) -> Result<(), AppError> {
    match service_id {
        "php" => {
            let ini = target_dir.join("php.ini");
            let dev_ini = target_dir.join("php.ini-development");
            if !ini.exists() && dev_ini.exists() {
                fs::copy(dev_ini, ini)?;
            }
        }
        "mysql" => {
            let ini = target_dir.join("my.ini");
            if !ini.exists() {
                fs::write(ini, "[mysqld]\nsql_mode=NO_ENGINE_SUBSTITUTION,STRICT_TRANS_TABLES\n")?;
            }
        }
        "mongodb" => {
            let conf = target_dir.join("mongod.conf");
            if !conf.exists() {
                fs::write(conf, "net:\n  bindIp: 127.0.0.1\n")?;
            }
        }
        "redis" => {
            let conf = target_dir.join("redis.conf");
            let win_conf = target_dir.join("redis.windows.conf");
            if !conf.exists() && win_conf.exists() {
                fs::copy(win_conf, conf)?;
            }
        }
        _ => {}
    }
    Ok(())
}
