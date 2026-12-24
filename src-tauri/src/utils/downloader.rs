use futures_util::StreamExt;
use serde::Serialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};

use crate::core::port::is_port_available;
use crate::error::AppError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub service_id: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedDownload {
    pub version: String,
    pub url: String,
}

fn http_client() -> Result<reqwest::Client, AppError> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        reqwest::header::ACCEPT,
        reqwest::header::HeaderValue::from_static("*/*"),
    );
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        reqwest::header::HeaderValue::from_static("en-US,en;q=0.9"),
    );
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .default_headers(headers)
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Config(format!("HTTP client error: {e}")))
}

/// Extracts the first substring matching `prefix` ... `suffix` (simple zero-dependency scraper).
fn extract_between<'a>(haystack: &'a str, prefix: &str, suffix: &str) -> Option<&'a str> {
    let start = haystack.find(prefix)? + prefix.len();
    let rest = &haystack[start..];
    let end = rest.find(suffix)?;
    Some(&rest[..end])
}

/// Dynamically resolves the latest official Windows x64 portable `.zip` URL for a service.
pub async fn resolve_latest_download_url(service_id: &str) -> Result<ResolvedDownload, AppError> {
    let client = http_client()?;

    match service_id {
        "mysql" => {
            // Query endoflife.date JSON API for the exact latest MySQL 8.4 LTS patch version.
            if let Ok(resp) = client.get("https://endoflife.date/api/mysql.json").send().await {
                if let Ok(cycles) = resp.json::<Vec<serde_json::Value>>().await {
                    for c in cycles {
                        if c["cycle"].as_str() == Some("8.4") {
                            if let Some(latest) = c["latest"].as_str() {
                                let url = format!(
                                    "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-{}-winx64.zip",
                                    latest
                                );
                                return Ok(ResolvedDownload {
                                    version: latest.to_string(),
                                    url,
                                });
                            }
                        }
                    }
                }
            }
            Ok(ResolvedDownload {
                version: "8.4.4".to_string(),
                url: "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.4-winx64.zip".to_string(),
            })
        }
        "php" => {
            if let Ok(resp) = client.get("https://windows.php.net/download/").send().await {
                if let Ok(html) = resp.text().await {
                    if let Some(rel) = extract_between(&html, "/downloads/releases/php-", "-nts-Win32-") {
                        if let Some(end_idx) = html.find(&format!("php-{rel}-nts-Win32-")) {
                            let slice = &html[end_idx..];
                            if let Some(zip_end) = slice.find("-x64.zip") {
                                let filename = format!("{}-x64.zip", &slice[..zip_end]);
                                return Ok(ResolvedDownload {
                                    version: rel.to_string(),
                                    url: format!("https://windows.php.net/downloads/releases/{filename}"),
                                });
                            }
                        }
                    }
                }
            }
            Ok(ResolvedDownload {
                version: "8.4".to_string(),
                url: "https://windows.php.net/downloads/releases/latest/php-8.4-nts-Win32-vs17-x64-latest.zip".to_string(),
            })
        }
        "redis" => {
            if let Ok(resp) = client
                .get("https://api.github.com/repos/redis-windows/redis-windows/releases/latest")
                .send()
                .await
            {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    let tag = json["tag_name"]
                        .as_str()
                        .unwrap_or("7.4.2")
                        .trim_start_matches('v')
                        .to_string();
                    if let Some(assets) = json["assets"].as_array() {
                        for asset in assets {
                            if let Some(url) = asset["browser_download_url"].as_str() {
                                if url.ends_with("Windows-x64-msys2.zip")
                                    || url.ends_with("Windows-x64-cygwin.zip")
                                {
                                    return Ok(ResolvedDownload {
                                        version: tag,
                                        url: url.to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            Ok(ResolvedDownload {
                version: "5.0.14.1".to_string(),
                url: "https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip".to_string(),
            })
        }
        "mongodb" => {
            if let Ok(resp) = client.get("https://downloads.mongodb.org/current.json").send().await {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    if let Some(versions) = json["versions"].as_array() {
                        if let Some(first) = versions.first() {
                            let ver = first["version"].as_str().unwrap_or("8.0.4").to_string();
                            if let Some(downloads) = first["downloads"].as_array() {
                                for d in downloads {
                                    if d["target"].as_str() == Some("windows")
                                        && d["arch"].as_str() == Some("x86_64")
                                    {
                                        if let Some(url) = d["archive"]["url"].as_str() {
                                            if url.ends_with(".zip") {
                                                return Ok(ResolvedDownload {
                                                    version: ver,
                                                    url: url.to_string(),
                                                });
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(ResolvedDownload {
                version: "8.0.4".to_string(),
                url: "https://fastdl.mongodb.org/windows/mongodb-windows-x86_64-8.0.4.zip".to_string(),
            })
        }
        "postgresql" => Ok(ResolvedDownload {
            version: "17.2".to_string(),
            url: "https://get.enterprisedb.com/postgresql/postgresql-17.2-1-windows-x64-binaries.zip".to_string(),
        }),
        _ => Err(AppError::ServiceNotFound(service_id.to_string())),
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

    let client = http_client()?;
    let req_res = client.get(url).send().await;

    let mut downloaded: u64 = 0;
    let mut total_bytes: Option<u64> = None;

    match req_res {
        Ok(response) => {
            if !response.status().is_success() {
                return Err(AppError::Config(format!(
                    "Server trả về mã lỗi HTTP {} ({})",
                    response.status(),
                    url
                )));
            }

            total_bytes = response.content_length();
            let mut file = File::create(&zip_path)?;
            let mut stream = response.bytes_stream();
            let mut last_emit: u64 = 0;

            while let Some(chunk) = stream.next().await {
                let bytes = chunk.map_err(|e| AppError::Config(format!("Lỗi đọc stream: {e}")))?;
                file.write_all(&bytes)?;
                downloaded += bytes.len() as u64;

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
            file.flush()?;
            drop(file);

            if let Some(expected) = total_bytes {
                if downloaded < expected {
                    return Err(AppError::Config(format!(
                        "File tải về chưa hoàn chỉnh ({} / {} bytes). Vui lòng thử lại hoặc dùng link/file .zip trực tiếp.",
                        downloaded, expected
                    )));
                }
            }
        }
        Err(req_err) => {
            // Fallback to system `curl` (built-in on Windows 10/11) if `reqwest` fails (e.g. proxy/IPv6/CDN reset).
            emit_progress(
                app,
                service_id,
                0,
                None,
                "downloading",
                "Đang thử tải lại bằng curl hệ thống...",
            );
            let mut curl = tokio::process::Command::new("curl");
            curl.args([
                "-L",
                "--fail",
                "--retry",
                "2",
                "-sS",
                "-A",
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                "-o",
                &zip_path.to_string_lossy(),
                url,
            ]);
            #[cfg(windows)]
            curl.creation_flags(CREATE_NO_WINDOW);

            let output = curl.output().await.map_err(|_| {
                AppError::Config(format!("Tải xuống thất bại: {req_err}"))
            })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(AppError::Config(format!(
                    "Tải xuống thất bại ({req_err}) | curl: {}",
                    stderr.trim()
                )));
            }
            downloaded = tokio::fs::metadata(&zip_path).await.map(|m| m.len()).unwrap_or(0);
        }
    }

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

/// Recursively searches for a MongoDB Compass `.exe` inside `dir`.
fn find_compass_exe(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_ascii_lowercase();
                if lower.ends_with(".exe")
                    && lower.contains("compass")
                    && !lower.contains("setup")
                    && !lower.contains("uninstall")
                {
                    return Some(path);
                }
            }
        } else if path.is_dir() {
            if let Some(found) = find_compass_exe(&path) {
                return Some(found);
            }
        }
    }
    None
}

/// Ensures phpMyAdmin, Adminer, or MongoDB Compass is downloaded and launches it.
pub async fn ensure_admin_ui_and_open(
    app: &AppHandle,
    base_dir: &Path,
    php_version: &str,
    tool: &str,
    db_port: u16,
) -> Result<(), AppError> {
    let tools_root = base_dir.join("bin").join("tools");
    let client = http_client()?;

    if tool == "pgadmin" {
        let pgadmin_dir = tools_root.join("pgadmin4");
        let candidates = [
            pgadmin_dir.join("runtime").join("pgAdmin4.exe"),
            PathBuf::from(r"C:\Program Files\pgAdmin 4\runtime\pgAdmin4.exe"),
            PathBuf::from(format!(
                r"{}\Programs\pgAdmin 4\runtime\pgAdmin4.exe",
                std::env::var("LOCALAPPDATA").unwrap_or_default()
            )),
        ];

        if let Some(exe) = candidates.iter().find(|p| p.exists()) {
            std::process::Command::new(exe).spawn()?;
            return Ok(());
        }

        emit_progress(app, "pgadmin", 0, None, "downloading", "Đang tìm bản pgAdmin 4 mới nhất...");
        let ver_json: serde_json::Value = client
            .get("https://www.pgadmin.org/versions.json")
            .send()
            .await
            .map_err(|e| AppError::Config(format!("Không lấy được phiên bản pgAdmin 4: {e}")))?
            .json()
            .await
            .map_err(|e| AppError::Config(format!("Lỗi JSON pgAdmin 4: {e}")))?;

        let ver = ver_json["pgadmin4"]["version"]
            .as_str()
            .unwrap_or("8.14");
        let url = format!(
            "https://ftp.postgresql.org/pub/pgadmin/pgadmin4/v{ver}/windows/pgadmin4-{ver}-x64.exe"
        );

        tokio::fs::create_dir_all(&pgadmin_dir).await?;
        let setup_exe = pgadmin_dir.join(format!("pgadmin4-{ver}-x64.exe"));
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Config(format!("Tải pgAdmin 4 lỗi: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Config(format!(
                "Tải pgAdmin 4 lỗi HTTP {} ({})",
                resp.status(),
                url
            )));
        }
        let total = resp.content_length();
        let mut file = File::create(&setup_exe)?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let mut last_emit: u64 = 0;
        while let Some(chunk) = stream.next().await {
            let bytes = chunk.map_err(|e| AppError::Config(format!("Lỗi đọc stream pgAdmin 4: {e}")))?;
            file.write_all(&bytes)?;
            downloaded += bytes.len() as u64;
            if downloaded - last_emit >= 524_288 || total == Some(downloaded) {
                last_emit = downloaded;
                emit_progress(app, "pgadmin", downloaded, total, "downloading", "Đang tải pgAdmin 4...");
            }
        }
        file.flush()?;
        drop(file);

        emit_progress(app, "pgadmin", downloaded, total, "installing", "Đang cài đặt pgAdmin 4 vào bin/tools/pgadmin4...");
        let dir_arg = format!("/DIR={}", pgadmin_dir.to_string_lossy());
        let status = tokio::process::Command::new(&setup_exe)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CURRENTUSER",
                &dir_arg,
            ])
            .status()
            .await?;
        let _ = tokio::fs::remove_file(&setup_exe).await;

        if !status.success() {
            return Err(AppError::Config("Cài đặt pgAdmin 4 thất bại".to_string()));
        }

        let installed_exe = pgadmin_dir.join("runtime").join("pgAdmin4.exe");
        if installed_exe.exists() {
            std::process::Command::new(&installed_exe).spawn()?;
        }
        return Ok(());
    }

    if tool == "compass" {
        let compass_dir = tools_root.join("compass");
        if find_compass_exe(&compass_dir).is_none() {
            emit_progress(app, "compass", 0, None, "downloading", "Đang tìm bản MongoDB Compass mới nhất...");
            let json: serde_json::Value = client
                .get("https://api.github.com/repos/mongodb-js/compass/releases/latest")
                .send()
                .await
                .map_err(|e| AppError::Config(format!("Không lấy được bản MongoDB Compass mới nhất: {e}")))?
                .json()
                .await
                .map_err(|e| AppError::Config(format!("Lỗi JSON Compass: {e}")))?;

            let mut zip_url: Option<String> = None;
            let mut exe_url: Option<String> = None;
            if let Some(assets) = json["assets"].as_array() {
                for a in assets {
                    if let Some(u) = a["browser_download_url"].as_str() {
                        if u.ends_with("win32-x64.zip") {
                            zip_url = Some(u.to_string());
                        } else if u.ends_with("win32-x64.exe") {
                            exe_url = Some(u.to_string());
                        }
                    }
                }
            }

            if let Some(url) = zip_url {
                tokio::fs::create_dir_all(&tools_root).await?;
                let tmp_zip = tools_root.join("compass.zip");
                let resp = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| AppError::Config(format!("Tải Compass lỗi: {e}")))?;
                if !resp.status().is_success() {
                    return Err(AppError::Config(format!("Tải Compass lỗi HTTP {}", resp.status())));
                }
                let total = resp.content_length();
                let mut file = File::create(&tmp_zip)?;
                let mut stream = resp.bytes_stream();
                let mut downloaded: u64 = 0;
                let mut last_emit: u64 = 0;
                while let Some(chunk) = stream.next().await {
                    let bytes = chunk.map_err(|e| AppError::Config(format!("Lỗi đọc stream Compass: {e}")))?;
                    file.write_all(&bytes)?;
                    downloaded += bytes.len() as u64;
                    if downloaded - last_emit >= 524_288 || total == Some(downloaded) {
                        last_emit = downloaded;
                        emit_progress(app, "compass", downloaded, total, "downloading", "Đang tải MongoDB Compass...");
                    }
                }
                file.flush()?;
                drop(file);

                emit_progress(app, "compass", downloaded, total, "extracting", "Đang giải nén MongoDB Compass...");
                let z = tmp_zip.clone();
                let d = compass_dir.clone();
                tokio::task::spawn_blocking(move || extract_zip_portable(&z, &d, "compass"))
                    .await
                    .map_err(|e| AppError::Config(e.to_string()))??;
                let _ = tokio::fs::remove_file(&tmp_zip).await;
            } else if let Some(url) = exe_url {
                tokio::fs::create_dir_all(&compass_dir).await?;
                let installer = compass_dir.join("MongoDBCompassSetup.exe");
                emit_progress(app, "compass", 0, None, "downloading", "Đang tải bộ cài MongoDB Compass...");
                let bytes = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| AppError::Config(format!("Tải Compass installer lỗi: {e}")))?
                    .bytes()
                    .await
                    .map_err(|e| AppError::Config(format!("Đọc Compass installer lỗi: {e}")))?;
                tokio::fs::write(&installer, &bytes).await?;
                std::process::Command::new(&installer).spawn()?;
                return Ok(());
            } else {
                return Err(AppError::Config(
                    "Không tìm thấy gói MongoDB Compass Windows x64".to_string(),
                ));
            }
        }

        let exe = find_compass_exe(&compass_dir).ok_or_else(|| {
            AppError::Config(format!(
                "Không tìm thấy file thực thi MongoDB Compass trong '{}'",
                compass_dir.display()
            ))
        })?;
        std::process::Command::new(&exe)
            .arg(format!("mongodb://127.0.0.1:{db_port}"))
            .spawn()?;
        return Ok(());
    }

    let php_exe = base_dir
        .join("bin")
        .join("php")
        .join(php_version)
        .join(if cfg!(windows) { "php.exe" } else { "php" });

    if !php_exe.exists() {
        return Err(AppError::Config(
            "Cần tải PHP trước (bấm 'Tải tự động' ở dòng PHP) để chạy giao diện Admin Web.".to_string(),
        ));
    }

    let (doc_root, port, open_url) = match tool {
        "phpmyadmin" => {
            let pma_dir = tools_root.join("phpmyadmin");
            if !pma_dir.join("index.php").exists() {
                let ver_json: serde_json::Value = client
                    .get("https://www.phpmyadmin.net/home_page/version.json")
                    .send()
                    .await
                    .map_err(|e| AppError::Config(format!("Không lấy được bản phpMyAdmin mới nhất: {e}")))?
                    .json()
                    .await
                    .map_err(|e| AppError::Config(format!("Lỗi JSON phpMyAdmin: {e}")))?;

                let ver = ver_json["version"].as_str().unwrap_or("5.2.2");
                let url = format!(
                    "https://files.phpmyadmin.net/phpMyAdmin/{ver}/phpMyAdmin-{ver}-all-languages.zip"
                );
                let tmp_zip = tools_root.join("pma.zip");
                tokio::fs::create_dir_all(&tools_root).await?;
                let bytes = client
                    .get(&url)
                    .send()
                    .await
                    .map_err(|e| AppError::Config(format!("Tải phpMyAdmin lỗi: {e}")))?
                    .bytes()
                    .await
                    .map_err(|e| AppError::Config(format!("Đọc phpMyAdmin lỗi: {e}")))?;
                tokio::fs::write(&tmp_zip, &bytes).await?;

                let z = tmp_zip.clone();
                let d = pma_dir.clone();
                tokio::task::spawn_blocking(move || extract_zip_portable(&z, &d, "phpmyadmin"))
                    .await
                    .map_err(|e| AppError::Config(e.to_string()))??;
                let _ = tokio::fs::remove_file(&tmp_zip).await;

                // Allow passwordless root login for local dev convenience.
                let cfg_inc = pma_dir.join("config.inc.php");
                if !cfg_inc.exists() {
                    let content = "<?php\n$cfg['blowfish_secret'] = 'dbrust_local_dev_secret_key_32bytes!';\n$i = 1;\n$cfg['Servers'][$i]['auth_type'] = 'config';\n$cfg['Servers'][$i]['user'] = 'root';\n$cfg['Servers'][$i]['password'] = '';\n$cfg['Servers'][$i]['host'] = '127.0.0.1';\n$cfg['Servers'][$i]['AllowNoPassword'] = true;\n";
                    tokio::fs::write(cfg_inc, content).await?;
                }
            }
            (pma_dir, 8088u16, "http://127.0.0.1:8088".to_string())
        }
        "adminer" => {
            let adm_dir = tools_root.join("adminer");
            let core_php = adm_dir.join("adminer-core.php");
            let idx = adm_dir.join("index.php");
            if !core_php.exists() {
                if idx.exists() {
                    tokio::fs::rename(&idx, &core_php).await?;
                } else {
                    tokio::fs::create_dir_all(&adm_dir).await?;
                    let bytes = client
                        .get("https://www.adminer.org/latest.php")
                        .send()
                        .await
                        .map_err(|e| AppError::Config(format!("Tải Adminer lỗi: {e}")))?
                        .bytes()
                        .await
                        .map_err(|e| AppError::Config(format!("Đọc Adminer lỗi: {e}")))?;
                    tokio::fs::write(&core_php, &bytes).await?;
                }
            }
            if !idx.exists() {
                let wrapper = r#"<?php
function adminer_object() {
    if (class_exists('Adminer\Adminer')) {
        return new class extends Adminer\Adminer {
            function login($login, $password) { return true; }
        };
    }
    return new class extends Adminer {
        function login($login, $password) { return true; }
    };
}
include __DIR__ . '/adminer-core.php';
"#;
                tokio::fs::write(&idx, wrapper).await?;
            }
            let url = format!(
                "http://127.0.0.1:8089/?pgsql=127.0.0.1:{db_port}&username=postgres"
            );
            (adm_dir, 8089u16, url)
        }
        _ => return Err(AppError::ServiceNotFound(tool.to_string())),
    };

    // Start PHP built-in web server on the admin port if not already listening.
    if is_port_available(port) {
        let ini_path = base_dir
            .join("bin")
            .join("php")
            .join(php_version)
            .join("php.ini");
        let mut cmd = std::process::Command::new(&php_exe);
        if ini_path.exists() {
            cmd.args(["-c", &ini_path.to_string_lossy()]);
        }
        cmd.args([
            "-S",
            &format!("127.0.0.1:{port}"),
            "-t",
            &doc_root.to_string_lossy(),
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.spawn()?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }

    open::that(open_url)
        .map_err(|e| AppError::Config(format!("Không mở được trình duyệt: {e}")))?;

    Ok(())
}

/// Extracts a local `.zip` archive already downloaded by the user into `bin/<service_id>/<version>/`.
pub async fn install_local_zip_service(
    base_dir: &Path,
    service_id: &str,
    version: &str,
    zip_path: &Path,
) -> Result<PathBuf, AppError> {
    if !zip_path.exists() {
        return Err(AppError::Config(format!(
            "Không tìm thấy file ZIP: {}",
            zip_path.display()
        )));
    }
    let target_dir = base_dir.join("bin").join(service_id).join(version);
    let zip_clone = zip_path.to_path_buf();
    let target_clone = target_dir.clone();
    let svc_clone = service_id.to_string();

    tokio::task::spawn_blocking(move || extract_zip_portable(&zip_clone, &target_clone, &svc_clone))
        .await
        .map_err(|e| AppError::Config(format!("Extract task panic: {e}")))??;

    Ok(target_dir)
}

fn extract_zip_portable(zip_path: &Path, target_dir: &Path, service_id: &str) -> Result<(), AppError> {
    if target_dir.exists() {
        if let Err(e) = fs::remove_dir_all(target_dir) {
            return Err(AppError::Config(format!(
                "Không thể xóa thư mục cũ '{}' ({}). Hãy chắc chắn đã Stop dịch vụ và đóng các cửa sổ đang mở thư mục này.",
                target_dir.display(),
                e
            )));
        }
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

    flatten_single_subdir(target_dir)?;
    prepare_default_configs(target_dir, service_id)?;

    Ok(())
}

fn flatten_single_subdir(dir: &Path) -> Result<(), AppError> {
    let entries: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();

    if entries.len() == 1 && entries[0].is_dir() {
        let tmp_inner = dir.join("__flatten_tmp__");
        fs::rename(&entries[0], &tmp_inner)?;
        for child in fs::read_dir(&tmp_inner)?.filter_map(|e| e.ok().map(|x| x.path())) {
            if let Some(name) = child.file_name() {
                fs::rename(&child, dir.join(name))?;
            }
        }
        let _ = fs::remove_dir_all(&tmp_inner);
    }
    Ok(())
}

fn prepare_default_configs(target_dir: &Path, service_id: &str) -> Result<(), AppError> {
    match service_id {
        "php" => {
            let ini = target_dir.join("php.ini");
            let dev_ini = target_dir.join("php.ini-development");
            if !ini.exists() && dev_ini.exists() {
                let mut content = fs::read_to_string(&dev_ini)?;
                for line in [
                    "extension_dir = \"ext\"",
                    "extension=curl",
                    "extension=fileinfo",
                    "extension=mbstring",
                    "extension=mysqli",
                    "extension=openssl",
                    "extension=pdo_mysql",
                    "extension=pdo_pgsql",
                    "extension=pgsql",
                ] {
                    content = content.replace(&format!(";{line}"), line);
                }
                fs::write(ini, content)?;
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
