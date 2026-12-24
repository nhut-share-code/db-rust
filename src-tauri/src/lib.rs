pub mod commands;
pub mod config;
pub mod core;
pub mod error;
pub mod services;
pub mod utils;

use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, RunEvent};

use crate::commands::service_commands;
use crate::config::AppConfig;
use crate::core::process::ProcessManager;
use crate::services::build_default_registry;
use crate::utils::tray::setup_system_tray;

fn resolve_portable_base_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    let base_dir = resolve_portable_base_dir();
    let config = AppConfig::load_or_create(&base_dir).unwrap_or_default();
    let registry = build_default_registry();
    let manager = Arc::new(ProcessManager::new(base_dir, registry, config));

    let mgr_for_setup = Arc::clone(&manager);
    let mgr_for_exit = Arc::clone(&manager);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(Arc::clone(&manager))
        .setup(move |app| {
            let handle = app.handle().clone();
            let mgr = Arc::clone(&mgr_for_setup);
            tauri::async_runtime::block_on(async move {
                mgr.attach_app_handle(handle).await;
            });
            setup_system_tray(app.handle(), Arc::clone(&mgr_for_setup))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            service_commands::list_services,
            service_commands::start_service,
            service_commands::stop_service,
            service_commands::restart_service,
            service_commands::start_all_services,
            service_commands::stop_all_services,
            service_commands::check_port,
            service_commands::update_service_port,
            service_commands::update_service_version,
            service_commands::get_service_logs,
            service_commands::open_service_config,
            service_commands::launch_quick_shell,
            service_commands::get_default_download_url,
            service_commands::download_service,
            service_commands::open_admin_ui,
            service_commands::install_service_from_zip,
            service_commands::redis_exec,
        ])
        .build(tauri::generate_context!())
        .expect("error while building DB-RUST tauri application");

    app.run(move |_app_handle, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            let mgr = Arc::clone(&mgr_for_exit);
            tauri::async_runtime::block_on(async move {
                mgr.stop_all().await;
            });
        }
    });
}
