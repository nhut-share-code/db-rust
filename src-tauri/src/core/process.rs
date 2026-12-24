use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::RwLock;

use crate::config::AppConfig;
use crate::core::monitor::ResourceMonitor;
use crate::core::port::is_port_available;
use crate::core::traits::{ManagedService, ServiceRuntimeInfo, ServiceStatus};
use crate::error::AppError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_LOG_LINES_PER_SERVICE: usize = 500;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub service_id: String,
    pub stream: LogStream,
    pub timestamp: DateTime<Utc>,
    pub line: String,
}

struct RunningProcess {
    child: Child,
    pid: u32,
}

/// Central orchestrator for service lifecycles, port checks, realtime logs, and graceful shutdown.
pub struct ProcessManager {
    base_dir: PathBuf,
    registry: HashMap<String, Arc<dyn ManagedService>>,
    config: RwLock<AppConfig>,
    processes: RwLock<HashMap<String, RunningProcess>>,
    statuses: RwLock<HashMap<String, ServiceStatus>>,
    logs: Arc<RwLock<HashMap<String, VecDeque<LogEntry>>>>,
    monitor: RwLock<ResourceMonitor>,
    app_handle: RwLock<Option<AppHandle>>,
}

impl ProcessManager {
    pub fn new(
        base_dir: PathBuf,
        registry: HashMap<String, Arc<dyn ManagedService>>,
        config: AppConfig,
    ) -> Self {
        let mut statuses = HashMap::new();
        for id in registry.keys() {
            statuses.insert(id.clone(), ServiceStatus::Stopped);
        }

        Self {
            base_dir,
            registry,
            config: RwLock::new(config),
            processes: RwLock::new(HashMap::new()),
            statuses: RwLock::new(statuses),
            logs: Arc::new(RwLock::new(HashMap::new())),
            monitor: RwLock::new(ResourceMonitor::new()),
            app_handle: RwLock::new(None),
        }
    }

    pub async fn attach_app_handle(&self, handle: AppHandle) {
        *self.app_handle.write().await = Some(handle);
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// Starts a single service after validating executable existence and port availability.
    pub async fn start_service(&self, service_id: &str) -> Result<ServiceRuntimeInfo, AppError> {
        let service = self
            .registry
            .get(service_id)
            .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?
            .clone();

        // Check if already running.
        {
            let mut procs = self.processes.write().await;
            if let Some(existing) = procs.get_mut(service_id) {
                if existing.child.try_wait()?.is_none() {
                    return Err(AppError::AlreadyRunning(
                        service_id.to_string(),
                        existing.pid,
                    ));
                }
                procs.remove(service_id);
            }
        }

        let svc_cfg = {
            let cfg = self.config.read().await;
            cfg.services
                .get(service_id)
                .cloned()
                .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?
        };

        // Check port conflict before spawning.
        if !is_port_available(svc_cfg.port) {
            let err = AppError::PortInUse {
                service: service_id.to_string(),
                port: svc_cfg.port,
            };
            self.set_status(service_id, ServiceStatus::Error(err.to_string()))
                .await;
            return Err(err);
        }

        let exe_path = service.executable_path(&self.base_dir, &svc_cfg.version);
        if !exe_path.exists() {
            let err = AppError::ExecutableNotFound(exe_path.to_string_lossy().to_string());
            self.set_status(service_id, ServiceStatus::Error(err.to_string()))
                .await;
            return Err(err);
        }

        // Run service-specific pre-start setup (e.g., create data dirs).
        service.pre_start_hook(&self.base_dir, &svc_cfg).await?;

        let args = service.build_command_args(&self.base_dir, &svc_cfg)?;
        let envs = service.env_vars(&self.base_dir, &svc_cfg);

        let mut cmd = Command::new(&exe_path);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        if let Some(parent) = exe_path.parent() {
            cmd.current_dir(parent);
        }
        for (k, v) in envs {
            cmd.env(k, v);
        }

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| AppError::SpawnFailed {
            service: service_id.to_string(),
            reason: e.to_string(),
        })?;

        let pid = child.id().unwrap_or(0);
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        {
            let mut procs = self.processes.write().await;
            procs.insert(service_id.to_string(), RunningProcess { child, pid });
        }
        self.set_status(service_id, ServiceStatus::Running).await;
        self.push_log(
            service_id,
            LogStream::System,
            format!("Started {} (PID: {}, Port: {})", service.display_name(), pid, svc_cfg.port),
        )
        .await;

        let handle_opt = self.app_handle.read().await.clone();
        if let Some(out) = stdout {
            Self::spawn_log_reader(
                service_id.to_string(),
                LogStream::Stdout,
                out,
                Arc::clone(&self.logs),
                handle_opt.clone(),
            );
        }
        if let Some(err) = stderr {
            Self::spawn_log_reader(
                service_id.to_string(),
                LogStream::Stderr,
                err,
                Arc::clone(&self.logs),
                handle_opt,
            );
        }

        self.get_service_info(service_id).await
    }

    /// Stops a running service gracefully if supported, otherwise terminates the process.
    pub async fn stop_service(&self, service_id: &str) -> Result<ServiceRuntimeInfo, AppError> {
        let service = self
            .registry
            .get(service_id)
            .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?
            .clone();

        let svc_cfg = {
            let cfg = self.config.read().await;
            cfg.services
                .get(service_id)
                .cloned()
                .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?
        };

        let mut running = {
            let mut procs = self.processes.write().await;
            procs
                .remove(service_id)
                .ok_or_else(|| AppError::NotRunning(service_id.to_string()))?
        };

        // Try graceful shutdown command first (e.g., mysqladmin / pg_ctl / redis-cli).
        if let Some((stop_bin, stop_args)) = service.graceful_stop_command(&self.base_dir, &svc_cfg)
        {
            let mut stop_cmd = Command::new(stop_bin);
            stop_cmd.args(stop_args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            stop_cmd.creation_flags(CREATE_NO_WINDOW);

            if let Ok(mut stop_child) = stop_cmd.spawn() {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(3),
                    stop_child.wait(),
                )
                .await;
            }
        }

        // Wait briefly for child to exit, otherwise force-kill.
        let exited = tokio::time::timeout(
            std::time::Duration::from_secs(3),
            running.child.wait(),
        )
        .await;

        if exited.is_err() {
            running
                .child
                .kill()
                .await
                .map_err(|e| AppError::StopFailed {
                    service: service_id.to_string(),
                    reason: e.to_string(),
                })?;
            let _ = running.child.wait().await;
        }

        self.set_status(service_id, ServiceStatus::Stopped).await;
        self.push_log(
            service_id,
            LogStream::System,
            format!("Stopped {} (PID: {})", service.display_name(), running.pid),
        )
        .await;

        self.get_service_info(service_id).await
    }

    pub async fn restart_service(&self, service_id: &str) -> Result<ServiceRuntimeInfo, AppError> {
        let is_running = self.processes.read().await.contains_key(service_id);
        if is_running {
            self.stop_service(service_id).await?;
        }
        self.start_service(service_id).await
    }

    pub async fn start_all(&self) -> Vec<Result<ServiceRuntimeInfo, AppError>> {
        let ids: Vec<String> = self.registry.keys().cloned().collect();
        let mut results = Vec::with_capacity(ids.len());
        for id in ids {
            results.push(self.start_service(&id).await);
        }
        results
    }

    pub async fn stop_all(&self) {
        let running_ids: Vec<String> = self.processes.read().await.keys().cloned().collect();
        for id in running_ids {
            let _ = self.stop_service(&id).await;
        }
    }

    pub async fn update_port(&self, service_id: &str, new_port: u16) -> Result<(), AppError> {
        if !self.registry.contains_key(service_id) {
            return Err(AppError::ServiceNotFound(service_id.to_string()));
        }
        let mut cfg = self.config.write().await;
        if let Some(svc) = cfg.services.get_mut(service_id) {
            svc.port = new_port;
        }
        cfg.save(&self.base_dir)?;
        Ok(())
    }

    pub async fn update_version(&self, service_id: &str, version: String) -> Result<(), AppError> {
        if !self.registry.contains_key(service_id) {
            return Err(AppError::ServiceNotFound(service_id.to_string()));
        }
        let mut cfg = self.config.write().await;
        if let Some(svc) = cfg.services.get_mut(service_id) {
            svc.version = version;
        }
        cfg.save(&self.base_dir)?;
        Ok(())
    }

    pub async fn get_config_path(&self, service_id: &str) -> Result<PathBuf, AppError> {
        let service = self
            .registry
            .get(service_id)
            .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?;
        let cfg = self.config.read().await;
        let svc_cfg = cfg
            .services
            .get(service_id)
            .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))?;
        Ok(service.config_path(&self.base_dir, &svc_cfg.version))
    }

    pub async fn get_all_bin_dirs(&self) -> Vec<PathBuf> {
        let cfg = self.config.read().await;
        self.registry
            .iter()
            .filter_map(|(id, svc)| {
                cfg.services
                    .get(id)
                    .map(|c| svc.bin_dir(&self.base_dir, &c.version))
            })
            .filter(|p| p.exists())
            .collect()
    }

    pub async fn get_logs(&self, service_id: &str) -> Vec<LogEntry> {
        let logs = self.logs.read().await;
        logs.get(service_id)
            .map(|q| q.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub async fn get_service_info(&self, service_id: &str) -> Result<ServiceRuntimeInfo, AppError> {
        let all = self.list_services().await;
        all.into_iter()
            .find(|s| s.id == service_id)
            .ok_or_else(|| AppError::ServiceNotFound(service_id.to_string()))
    }

    /// Reconciles child exit states, samples CPU/RAM with `sysinfo`, and returns status snapshots.
    pub async fn list_services(&self) -> Vec<ServiceRuntimeInfo> {
        // Reconcile unexpectedly exited processes.
        let mut crashed: Vec<(String, Option<i32>)> = Vec::new();
        {
            let mut procs = self.processes.write().await;
            let ids: Vec<String> = procs.keys().cloned().collect();
            for id in ids {
                if let Some(p) = procs.get_mut(&id) {
                    if let Ok(Some(exit)) = p.child.try_wait() {
                        crashed.push((id.clone(), exit.code()));
                        procs.remove(&id);
                    }
                }
            }
        }
        for (id, code) in crashed {
            let msg = format!("Process exited unexpectedly (code: {:?})", code);
            self.set_status(&id, ServiceStatus::Error(msg.clone())).await;
            self.push_log(&id, LogStream::System, msg).await;
        }

        let pids_map: HashMap<String, u32> = self
            .processes
            .read()
            .await
            .iter()
            .map(|(k, v)| (k.clone(), v.pid))
            .collect();

        let raw_pids: Vec<u32> = pids_map.values().copied().collect();
        let metrics = if raw_pids.is_empty() {
            HashMap::new()
        } else {
            self.monitor.write().await.sample_pids(&raw_pids)
        };

        let cfg = self.config.read().await;
        let statuses = self.statuses.read().await;

        let mut list = Vec::with_capacity(self.registry.len());
        for (id, svc) in &self.registry {
            let svc_cfg = cfg.services.get(id);
            let version = svc_cfg
                .map(|c| c.version.clone())
                .unwrap_or_else(|| "default".to_string());
            let port = svc_cfg.map(|c| c.port).unwrap_or_else(|| svc.default_port());
            let pid = pids_map.get(id).copied();
            let m = pid.and_then(|p| metrics.get(&p)).copied().unwrap_or_default();
            let status = statuses.get(id).cloned().unwrap_or(ServiceStatus::Stopped);

            let ver_str = svc_cfg.map(|c| c.version.as_str()).unwrap_or("default");
            list.push(ServiceRuntimeInfo {
                id: id.clone(),
                display_name: svc.display_name().to_string(),
                category: svc.category(),
                status,
                version: version.clone(),
                port,
                pid,
                cpu_usage: m.cpu_usage,
                memory_bytes: m.memory_bytes,
                config_path: svc
                    .config_path(&self.base_dir, ver_str)
                    .to_string_lossy()
                    .to_string(),
                installed: svc.executable_path(&self.base_dir, &version).exists(),
            });
        }
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list
    }

    async fn set_status(&self, service_id: &str, status: ServiceStatus) {
        self.statuses
            .write()
            .await
            .insert(service_id.to_string(), status);
    }

    async fn push_log(&self, service_id: &str, stream: LogStream, line: String) {
        let entry = LogEntry {
            service_id: service_id.to_string(),
            stream,
            timestamp: Utc::now(),
            line,
        };
        {
            let mut logs = self.logs.write().await;
            let buf = logs.entry(service_id.to_string()).or_default();
            if buf.len() >= MAX_LOG_LINES_PER_SERVICE {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }
        if let Some(handle) = self.app_handle.read().await.as_ref() {
            let _ = handle.emit("service-log", &entry);
        }
    }

    fn spawn_log_reader<R>(
        service_id: String,
        stream: LogStream,
        reader: R,
        logs: Arc<RwLock<HashMap<String, VecDeque<LogEntry>>>>,
        app_handle: Option<AppHandle>,
    ) where
        R: tokio::io::AsyncRead + Unpin + Send + 'static,
    {
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let entry = LogEntry {
                    service_id: service_id.clone(),
                    stream: stream.clone(),
                    timestamp: Utc::now(),
                    line,
                };
                {
                    let mut map = logs.write().await;
                    let buf = map.entry(service_id.clone()).or_default();
                    if buf.len() >= MAX_LOG_LINES_PER_SERVICE {
                        buf.pop_front();
                    }
                    buf.push_back(entry.clone());
                }
                if let Some(handle) = app_handle.as_ref() {
                    let _ = handle.emit("service-log", &entry);
                }
            }
        });
    }
}
