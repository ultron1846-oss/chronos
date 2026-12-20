// Chronos Desktop Application
// Tauri-based desktop app for Chronos Symbolic AI
// Bundles the chronos binary as a sidecar and serves the web UI via WebView

use tauri::{
    menu::{Menu, MenuItem, SubmenuBuilder, PredefinedMenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    Manager, Runtime, AppHandle, WindowEvent, Emitter,
};
use tauri_plugin_updater::UpdaterExt;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

#[cfg(desktop)]
use tauri_plugin_shell::process::CommandChild;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct AppState {
    sidecar_process: Option<u32>,
    auto_start: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            sidecar_process: None,
            auto_start: false,
        }
    }
}

type SharedState = Arc<Mutex<AppState>>;

#[tauri::command]
async fn check_sidecar_exists(app: tauri::AppHandle) -> Result<bool, String> {
    let sidecar_path = get_sidecar_path(&app)?;
    Ok(sidecar_path.exists())
}

#[tauri::command]
async fn start_sidecar(app: tauri::AppHandle, state: tauri::State<'_, SharedState>) -> Result<String, String> {
    let sidecar_path = get_sidecar_path(&app)?;

    if !sidecar_path.exists() {
        return Err("Sidecar binary not found".to_string());
    }

    let mut state_guard = state.lock().await;

    if state_guard.sidecar_process.is_some() {
        return Ok("Sidecar already running".to_string());
    }

    #[cfg(target_os = "windows")]
    let child = std::process::Command::new(&sidecar_path)
        .arg("serve")
        .arg("--port")
        .arg("8080")
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn()
        .map_err(|e| format!("Failed to start sidecar: {}", e))?;

    #[cfg(not(target_os = "windows"))]
    let child = std::process::Command::new(&sidecar_path)
        .arg("serve")
        .arg("--port")
        .arg("8080")
        .spawn()
        .map_err(|e| format!("Failed to start sidecar: {}", e))?;

    let pid = child.id();
    state_guard.sidecar_process = Some(pid);

    // Detach so it runs independently
    std::mem::forget(child);

    Ok(format!("Sidecar started with PID {}", pid))
}

#[tauri::command]
async fn stop_sidecar(state: tauri::State<'_, SharedState>) -> Result<String, String> {
    let mut state_guard = state.lock().await;

    if let Some(pid) = state_guard.sidecar_process.take() {
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output()
                .map_err(|e| format!("Failed to stop sidecar: {}", e))?;
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::process::Command::new("kill")
                .args([pid.to_string()])
                .output()
                .map_err(|e| format!("Failed to stop sidecar: {}", e))?;
        }
        Ok(format!("Sidecar stopped (PID: {})", pid))
    } else {
        Ok("Sidecar not running".to_string())
    }
}

#[tauri::command]
async fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
async fn check_updates(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let updater = app.updater();
    match updater.check().await {
        Ok(Some(update)) => Ok(Some(update.version)),
        Ok(None) => Ok(None),
        Err(e) => Err(format!("Update check failed: {}", e)),
    }
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let updater = app.updater();
    match updater.check().await {
        Ok(Some(update)) => {
            update.download_and_install(|_chunk, _content_length| {}, || {}).await
                .map_err(|e| format!("Update install failed: {}", e))
        }
        Ok(None) => Err("No update available".to_string()),
        Err(e) => Err(format!("Update check failed: {}", e)),
    }
}

#[tauri::command]
async fn set_auto_start(state: tauri::State<'_, SharedState>, enabled: bool) -> Result<(), String> {
    let mut state_guard = state.lock().await;
    state_guard.auto_start = enabled;

    // Platform-specific auto-start registration would go here
    // For now, just store the preference
    Ok(())
}

#[tauri::command]
async fn get_auto_start(state: tauri::State<'_, SharedState>) -> Result<bool, String> {
    let state_guard = state.lock().await;
    Ok(state_guard.auto_start)
}

#[tauri::command]
async fn open_file_dialog(app: tauri::AppHandle) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;

    let result = app.dialog()
        .file()
        .add_filter("Chronos Files", &["chronos"])
        .add_filter("All Files", &["*"])
        .pick_file()
        .await
        .map_err(|e| format!("Dialog error: {}", e))?;

    Ok(result.map(|p| p.into_path().unwrap()))
}

#[tauri::command]
async fn save_file_dialog(app: tauri::AppHandle, content: String) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;

    let result = app.dialog()
        .file()
        .add_filter("Chronos Files", &["chronos"])
        .add_filter("All Files", &["*"])
        .set_file_name("proof.chronos")
        .save_file()
        .await
        .map_err(|e| format!("Dialog error: {}", e))?;

    if let Some(path) = result {
        let path_buf = path.into_path().unwrap();
        tokio::fs::write(&path_buf, content).await
            .map_err(|e| format!("Write failed: {}", e))?;
        Ok(Some(path_buf))
    } else {
        Ok(None)
    }
}

#[tauri::command]
async fn read_file(path: PathBuf) -> Result<String, String> {
    tokio::fs::read_to_string(path).await
        .map_err(|e| format!("Read failed: {}", e))
}

#[tauri::command]
async fn write_file(path: PathBuf, content: String) -> Result<(), String> {
    tokio::fs::write(path, content).await
        .map_err(|e| format!("Write failed: {}", e))
}

fn get_sidecar_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let resource_dir = app.path().resource_dir()
        .map_err(|e| format!("Failed to get resource dir: {}", e))?;
    Ok(resource_dir.join("sidecar").join(if cfg!(target_os = "windows") { "chronos.exe" } else { "chronos" }))
}

fn create_app_menu<R: Runtime>(app: &AppHandle<R>) -> Result<Menu<R>, Box<dyn std::error::Error>> {
    let file_menu = SubmenuBuilder::new(app, "File")
        .item(&MenuItem::with_id(app, "new", "New Proof", true, None::<&str>)?)
        .item(&MenuItem::with_id(app, "open", "Open...", true, None::<&str>)?)
        .item(&MenuItem::with_id(app, "save", "Save", true, None::<&str>)?)
        .item(&MenuItem::with_id(app, "save_as", "Save As...", true, None::<&str>)?)
        .separator()
        .item(&MenuItem::with_id(app, "quit", "Quit", true, Some("CmdOrCtrl+Q"))?)
        .build()?;

    let edit_menu = SubmenuBuilder::new(app, "Edit")
        .item(&PredefinedMenuItem::undo(app, None)?)
        .item(&PredefinedMenuItem::redo(app, None)?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, None)?)
        .item(&PredefinedMenuItem::copy(app, None)?)
        .item(&PredefinedMenuItem::paste(app, None)?)
        .item(&PredefinedMenuItem::select_all(app, None)?)
        .build()?;

    let view_menu = SubmenuBuilder::new(app, "View")
        .item(&MenuItem::with_id(app, "toggle_theme", "Toggle Theme", true, Some("CmdOrCtrl+T"))?)
        .item(&MenuItem::with_id(app, "zoom_in", "Zoom In", true, Some("CmdOrCtrl+="))?)
        .item(&MenuItem::with_id(app, "zoom_out", "Zoom Out", true, Some("CmdOrCtrl+-"))?)
        .item(&MenuItem::with_id(app, "zoom_reset", "Reset Zoom", true, Some("CmdOrCtrl+0"))?)
        .separator()
        .item(&MenuItem::with_id(app, "toggle_devtools", "Toggle Developer Tools", true, Some("CmdOrCtrl+Shift+I"))?)
        .build()?;

    let help_menu = SubmenuBuilder::new(app, "Help")
        .item(&MenuItem::with_id(app, "docs", "Documentation", true, None::<&str>)?)
        .item(&MenuItem::with_id(app, "github", "GitHub Repository", true, None::<&str>)?)
        .separator()
        .item(&MenuItem::with_id(app, "check_updates", "Check for Updates...", true, None::<&str>)?)
        .item(&MenuItem::with_id(app, "about", "About Chronos", true, None::<&str>)?)
        .build()?;

    Menu::builder(app)
        .item(&file_menu)
        .item(&edit_menu)
        .item(&view_menu)
        .item(&help_menu)
        .build()
}

fn create_tray_menu<R: Runtime>(app: &AppHandle<R>) -> Result<Menu<R>, Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "tray_show", "Show Chronos", true, None::<&str>)?;
    let hide_item = MenuItem::with_id(app, "tray_hide", "Hide Chronos", true, None::<&str>)?;
    let auto_start_item = MenuItem::with_id(app, "tray_auto_start", "Auto-start on Login", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;

    Menu::builder(app)
        .item(&show_item)
        .item(&hide_item)
        .separator()
        .item(&auto_start_item)
        .separator()
        .item(&quit_item)
        .build()
}

async fn handle_menu_event(app: &AppHandle, event: &tauri::menu::MenuEvent) {
    match event.id.as_ref() {
        "new" => {
            let _ = app.emit("menu-new", ());
        }
        "open" => {
            let _ = app.emit("menu-open", ());
        }
        "save" => {
            let _ = app.emit("menu-save", ());
        }
        "save_as" => {
            let _ = app.emit("menu-save-as", ());
        }
        "quit" => {
            app.exit(0);
        }
        "toggle_theme" => {
            let _ = app.emit("menu-toggle-theme", ());
        }
        "zoom_in" => {
            let _ = app.emit("menu-zoom-in", ());
        }
        "zoom_out" => {
            let _ = app.emit("menu-zoom-out", ());
        }
        "zoom_reset" => {
            let _ = app.emit("menu-zoom-reset", ());
        }
        "toggle_devtools" => {
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(debug_assertions)]
                window.open_devtools();
            }
        }
        "docs" => {
            let _ = tauri_plugin_shell::process::Command::new("open")
                .arg("https://github.com/farsh/chronos")
                .spawn();
        }
        "github" => {
            let _ = tauri_plugin_shell::process::Command::new("open")
                .arg("https://github.com/farsh/chronos")
                .spawn();
        }
        "check_updates" => {
            let _ = app.emit("menu-check-updates", ());
        }
        "about" => {
            let _ = app.emit("menu-about", ());
        }
        "tray_show" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        "tray_hide" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
            }
        }
        "tray_auto_start" => {
            let _ = app.emit("menu-toggle-auto-start", ());
        }
        "tray_quit" => {
            app.exit(0);
        }
        _ => {}
    }
}

async fn handle_tray_event(app: &AppHandle, event: &TrayIconEvent) {
    match event {
        TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. } => {
            if let Some(window) = app.get_webview_window("main") {
                let is_visible = window.is_visible().unwrap_or(false);
                if is_visible {
                    let _ = window.hide();
                } else {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        }
        TrayIconEvent::DoubleClick { .. } => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }
        _ => {}
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = Arc::new(Mutex::new(AppState::default()));

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_clipboard::init())
        .plugin(tauri_plugin_global_shortcut::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_tray_icon::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            check_sidecar_exists,
            start_sidecar,
            stop_sidecar,
            get_app_version,
            check_updates,
            install_update,
            set_auto_start,
            get_auto_start,
            open_file_dialog,
            save_file_dialog,
            read_file,
            write_file,
            chronos_cli::native_server::local_ai_translate,
            chronos_cli::native_server::local_ai_predict_tactic,
            chronos_cli::native_server::local_ai_select_premises,
        ])
        .setup(|app| {
            // Set up app menu
            let menu = create_app_menu(app)?;
            app.set_menu(menu)?;

            // Handle menu events
            app.on_menu_event(|app, event| {
                tauri::async_runtime::spawn(handle_menu_event(app.app_handle(), event));
            });

            // Set up system tray
            let tray_menu = create_tray_menu(app)?;
            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&tray_menu)
                .on_tray_icon_event(|app, event| {
                    tauri::async_runtime::spawn(handle_tray_event(app.app_handle(), event));
                })
                .show_menu_on_left_click(false)
                .build(app)?;

            // Auto-start sidecar if enabled
            let app_handle = app.app_handle().clone();
            let state_clone = state.clone();
            tauri::async_runtime::spawn(async move {
                let auto_start = {
                    let guard = state_clone.lock().await;
                    guard.auto_start
                };
                if auto_start {
                    let _ = start_sidecar(app_handle, tauri::State::new(state_clone)).await;
                }
            });

            // Handle window close - hide instead of quit if tray exists
            let app_handle = app.app_handle().clone();
            app_handle.on_window_event(move |window, event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    // Check if we should hide to tray instead of quit
                    let tray_exists = window.app_handle().tray_by_id("main").is_some();
                    if tray_exists {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|_app_handle, event| match event {
            tauri::RunEvent::ExitRequested { api, .. } => {
                api.prevent_exit();
            }
            _ => {}
        });
}

fn main() {
    run();
}