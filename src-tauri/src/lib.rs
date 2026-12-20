pub mod commands;
pub mod core;
pub mod service;
pub mod tray;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::menu::{MenuBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{Manager, RunEvent, WindowEvent};

use crate::service::PlistCache;

pub struct AppState {
    pub plist_cache: Arc<PlistCache>,
    pub allow_quit: AtomicBool,
    pub last_tray_refresh: Mutex<Option<Instant>>,
    pub last_tray_fingerprint: Mutex<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            plist_cache: Arc::new(PlistCache::default()),
            allow_quit: AtomicBool::new(false),
            last_tray_refresh: Mutex::new(None),
            last_tray_fingerprint: Mutex::new(String::new()),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Native macOS application menu so Cmd+Q cleanly exits while Cmd+W / red close hides to menu bar
            #[cfg(target_os = "macos")]
            {
                let quit_item =
                    tauri::menu::MenuItemBuilder::with_id("app_quit", "Quit LaunchDock")
                        .accelerator("CmdOrCtrl+Q")
                        .build(app)?;
                let app_submenu = SubmenuBuilder::new(app, "LaunchDock")
                    .about(None)
                    .separator()
                    .hide()
                    .hide_others()
                    .show_all()
                    .separator()
                    .item(&quit_item)
                    .build()?;

                let edit_submenu = SubmenuBuilder::new(app, "Edit")
                    .undo()
                    .redo()
                    .separator()
                    .cut()
                    .copy()
                    .paste()
                    .select_all()
                    .build()?;

                let window_submenu = SubmenuBuilder::new(app, "Window")
                    .minimize()
                    .item(&PredefinedMenuItem::close_window(app, None)?)
                    .build()?;

                let menu = MenuBuilder::new(app)
                    .item(&app_submenu)
                    .item(&edit_submenu)
                    .item(&window_submenu)
                    .build()?;
                app.set_menu(menu)?;

                app.on_menu_event(|app_handle, event| {
                    if event.id().as_ref() == "app_quit" {
                        let state = app_handle.state::<AppState>();
                        state.allow_quit.store(true, Ordering::SeqCst);
                        app_handle.exit(0);
                    }
                });
            }

            tray::init_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { .. } = event {
                // Let the WebView window destroy itself so WKWebView RSS is released (<40 MiB idle),
                // then switch macOS activation policy to Accessory (menu-bar-only).
                if window.label() == "main" {
                    #[cfg(target_os = "macos")]
                    {
                        let _ = window
                            .app_handle()
                            .set_activation_policy(tauri::ActivationPolicy::Accessory);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_jobs,
            commands::get_job_detail,
            commands::preview_action,
            commands::execute_action,
            commands::read_job_logs,
            commands::preview_job_save,
            commands::save_job_config,
            commands::list_job_backups,
            commands::restore_job_backup,
            commands::preview_template_xml,
            commands::create_job_from_template,
            commands::run_doctor_all,
            commands::apply_doctor_fix,
            commands::get_prefs,
            commands::set_pinned_jobs,
            commands::set_locale,
            commands::reveal_in_finder,
            commands::open_in_default_editor,
        ])
        .build(tauri::generate_context!())
        .expect("error while building LaunchDock");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, .. } => {
            let state = app_handle.state::<AppState>();
            if !state.allow_quit.load(Ordering::SeqCst) {
                api.prevent_exit();
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows,
            ..
        } => {
            if !has_visible_windows {
                tray::show_or_create_main_window(app_handle, None);
            }
        }
        _ => {}
    });
}
