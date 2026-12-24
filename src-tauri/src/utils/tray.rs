use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::core::process::ProcessManager;

pub fn setup_system_tray(app: &AppHandle, manager: Arc<ProcessManager>) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show DB-RUST", true, None::<&str>)?;
    let start_all_item = MenuItem::with_id(app, "start_all", "Start All Services", true, None::<&str>)?;
    let stop_all_item = MenuItem::with_id(app, "stop_all", "Stop All Services", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &start_all_item, &stop_all_item, &quit_item])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("DB-RUST - Local Dev Stack");

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(move |app, event| {
            let mgr = Arc::clone(&manager);
            match event.id.as_ref() {
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "start_all" => {
                    tauri::async_runtime::spawn(async move {
                        let _ = mgr.start_all().await;
                    });
                }
                "stop_all" => {
                    tauri::async_runtime::spawn(async move {
                        mgr.stop_all().await;
                    });
                }
                "quit" => {
                    tauri::async_runtime::block_on(async move {
                        mgr.stop_all().await;
                    });
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}
