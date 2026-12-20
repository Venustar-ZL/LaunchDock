use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::core::models::{JobAction, JobStatus, JobSummary};
use crate::service;
use crate::AppState;

const TRAY_ID: &str = "launchdock-tray";
const STALE_THRESHOLD: Duration = Duration::from_secs(5);

pub fn init_tray(app: &AppHandle) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let (jobs, _) = service::quick_refresh_summary(&state.plist_cache);
    let menu = build_tray_menu(app, &jobs)?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;
    let failed_count = count_failed(&jobs);

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon)
        .tooltip("LaunchDock")
        .menu(&menu)
        .show_menu_on_left_click(true);

    if failed_count > 0 {
        builder = builder.title(format!("{failed_count}"));
    }

    builder
        .on_menu_event(|app, event| {
            handle_tray_menu_event(app, event.id().as_ref());
        })
        .on_tray_icon_event(|tray, event| {
            // Zero background polling when closed: refresh only when user interacts with tray icon
            let should_refresh = matches!(
                event,
                TrayIconEvent::Enter { .. }
                    | TrayIconEvent::Click {
                        button_state: MouseButtonState::Down,
                        ..
                    }
            );
            if should_refresh {
                refresh_tray_if_stale(tray.app_handle());
            }
        })
        .build(app)?;

    if let Ok(mut guard) = state.last_tray_refresh.lock() {
        *guard = Some(Instant::now());
    }

    Ok(())
}

pub fn sync_tray_from_jobs(app: &AppHandle, jobs: &[JobSummary]) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };

    let fingerprint = tray_fingerprint(jobs);
    let state = app.state::<AppState>();
    let changed = {
        let mut fp_guard = state
            .last_tray_fingerprint
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *fp_guard == fingerprint {
            false
        } else {
            *fp_guard = fingerprint;
            true
        }
    };

    if let Ok(mut guard) = state.last_tray_refresh.lock() {
        *guard = Some(Instant::now());
    };

    if !changed {
        return;
    }

    if let Ok(menu) = build_tray_menu(app, jobs) {
        let _ = tray.set_menu(Some(menu));
    }
    let failed = count_failed(jobs);
    let title = if failed > 0 {
        Some(format!("{failed}"))
    } else {
        Some(String::new())
    };
    let _ = tray.set_title(title);
}

fn tray_fingerprint(jobs: &[JobSummary]) -> String {
    let mut out = String::with_capacity(256);
    out.push_str(&jobs.len().to_string());
    for j in jobs {
        if j.pinned || matches!(j.status, JobStatus::Failed | JobStatus::InvalidConfig | JobStatus::Running) {
            out.push('|');
            out.push_str(&j.label);
            out.push(':');
            out.push_str(match j.status {
                JobStatus::Running => "R",
                JobStatus::Waiting => "W",
                JobStatus::Failed => "F",
                JobStatus::Disabled => "D",
                JobStatus::NotLoaded => "N",
                JobStatus::InvalidConfig => "I",
            });
            if let Some(pid) = j.pid {
                out.push('#');
                out.push_str(&pid.to_string());
            }
            if j.pinned {
                out.push('*');
            }
        }
    }
    out
}

pub fn refresh_tray_now(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (jobs, _) = service::quick_refresh_summary(&state.plist_cache);
    sync_tray_from_jobs(app, &jobs);
}

pub fn refresh_tray_if_stale(app: &AppHandle) {
    let state = app.state::<AppState>();
    let is_stale = state
        .last_tray_refresh
        .lock()
        .ok()
        .and_then(|g| *g)
        .map(|t| t.elapsed() >= STALE_THRESHOLD)
        .unwrap_or(true);
    if is_stale {
        refresh_tray_now(app);
    }
}

fn count_failed(jobs: &[JobSummary]) -> usize {
    jobs.iter()
        .filter(|j| matches!(j.status, JobStatus::Failed | JobStatus::InvalidConfig))
        .count()
}

fn build_tray_menu(app: &AppHandle, jobs: &[JobSummary]) -> tauri::Result<Menu<Wry>> {
    let running = jobs
        .iter()
        .filter(|j| j.status == JobStatus::Running)
        .count();
    let failed: Vec<&JobSummary> = jobs
        .iter()
        .filter(|j| matches!(j.status, JobStatus::Failed | JobStatus::InvalidConfig))
        .collect();
    let pinned: Vec<&JobSummary> = jobs.iter().filter(|j| j.pinned).collect();

    let summary_text = if failed.is_empty() {
        format!(
            "LaunchDock  ·  {} total · {} running",
            jobs.len(),
            running
        )
    } else {
        format!(
            "LaunchDock  ·  {} running · {} failed",
            running,
            failed.len()
        )
    };

    let mut builder = MenuBuilder::new(app);
    let header = MenuItemBuilder::with_id("status_header", summary_text)
        .enabled(false)
        .build(app)?;
    builder = builder.item(&header).separator();

    if !failed.is_empty() {
        let failed_header = MenuItemBuilder::with_id("failed_header", "Failed / Invalid Jobs")
            .enabled(false)
            .build(app)?;
        builder = builder.item(&failed_header);
        for job in failed.iter().take(5) {
            let suffix = job
                .last_exit_code
                .map(|c| format!(" (exit {c})"))
                .unwrap_or_default();
            let item = MenuItemBuilder::with_id(
                format!("select:{}", job.label),
                format!("⚠  {}{}", job.label, suffix),
            )
            .build(app)?;
            builder = builder.item(&item);
        }
        builder = builder.separator();
    }

    if !pinned.is_empty() {
        let pinned_header = MenuItemBuilder::with_id("pinned_header", "Pinned Jobs")
            .enabled(false)
            .build(app)?;
        builder = builder.item(&pinned_header);

        for job in pinned {
            let dot = match job.status {
                JobStatus::Running => "●",
                JobStatus::Waiting => "○",
                JobStatus::Failed | JobStatus::InvalidConfig => "⚠",
                JobStatus::Disabled | JobStatus::NotLoaded => "◌",
            };
            let title = match job.pid {
                Some(pid) => format!("{dot}  {} (PID {pid})", job.label),
                None => format!("{dot}  {}", job.label),
            };
            let mut sub = SubmenuBuilder::new(app, title);
            let open_item =
                MenuItemBuilder::with_id(format!("select:{}", job.label), "Inspect in LaunchDock")
                    .build(app)?;
            sub = sub.item(&open_item).separator();

            if job.loaded {
                let start_item =
                    MenuItemBuilder::with_id(format!("act:start:{}", job.label), "Run Now (kickstart)")
                        .build(app)?;
                let restart_item =
                    MenuItemBuilder::with_id(format!("act:restart:{}", job.label), "Restart")
                        .build(app)?;
                sub = sub.item(&start_item).item(&restart_item);
                if job.pid.is_some() {
                    let stop_item =
                        MenuItemBuilder::with_id(format!("act:stop:{}", job.label), "Stop (SIGTERM)")
                            .build(app)?;
                    sub = sub.item(&stop_item);
                }
                let unload_item =
                    MenuItemBuilder::with_id(format!("act:unload:{}", job.label), "Unload (bootout)")
                        .build(app)?;
                sub = sub.item(&unload_item);
            } else {
                let load_item =
                    MenuItemBuilder::with_id(format!("act:load:{}", job.label), "Load (bootstrap)")
                        .build(app)?;
                sub = sub.item(&load_item);
            }

            builder = builder.item(&sub.build()?);
        }
        builder = builder.separator();
    }

    let open_main = MenuItemBuilder::with_id("open_main", "Open LaunchDock").build(app)?;
    let refresh = MenuItemBuilder::with_id("refresh_tray", "Refresh Now").build(app)?;
    let quit = MenuItemBuilder::with_id("quit_app", "Quit LaunchDock").build(app)?;

    builder
        .item(&open_main)
        .item(&refresh)
        .separator()
        .item(&quit)
        .build()
}

fn handle_tray_menu_event(app: &AppHandle, id: &str) {
    match id {
        "open_main" => {
            show_or_create_main_window(app, None);
        }
        "refresh_tray" => {
            refresh_tray_now(app);
        }
        "quit_app" => {
            let state = app.state::<AppState>();
            state.allow_quit.store(true, Ordering::SeqCst);
            app.exit(0);
        }
        other => {
            if let Some(label) = other.strip_prefix("select:") {
                show_or_create_main_window(app, Some(label.to_string()));
            } else if let Some(rest) = other.strip_prefix("act:") {
                if let Some((act_str, label)) = rest.split_once(':') {
                    let action = match act_str {
                        "start" => Some(JobAction::Start),
                        "stop" => Some(JobAction::Stop),
                        "restart" => Some(JobAction::Restart),
                        "load" => Some(JobAction::Load),
                        "unload" => Some(JobAction::Unload),
                        _ => None,
                    };
                    if let Some(action) = action {
                        let state = app.state::<AppState>();
                        let _ = service::execute_job_action(&state.plist_cache, label, action);
                        refresh_tray_now(app);
                    }
                }
            }
        }
    }
}

pub fn show_or_create_main_window(app: &AppHandle, select_label: Option<String>) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        if let Some(label) = select_label {
            let _ = win.emit("tray-select-job", label);
        }
        return;
    }

    if let Some(cfg) = app.config().app.windows.first() {
        if let Ok(win) = tauri::WebviewWindowBuilder::from_config(app, cfg).and_then(|b| b.build())
        {
            let _ = win.show();
            let _ = win.set_focus();
            if let Some(label) = select_label {
                let app_clone = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(350));
                    let _ = app_clone.emit("tray-select-job", label);
                });
            }
        }
    }
}
