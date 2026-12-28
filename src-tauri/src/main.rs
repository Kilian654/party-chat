#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tray;

use party_core::{ALL, App as Core, Event, NetConfig};
use serde_json::{Value, json};
use std::collections::HashSet;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::broadcast::error::RecvError;

/// Ob ein Symbol im Infobereich vorhanden ist. Ohne darf das Fenster nicht verschwinden.
struct Tray(bool);

#[tauri::command]
async fn call(core: State<'_, Core>, cmd: String, args: Value) -> Result<Value, String> {
    core.dispatch(&cmd, args).await
}

fn to_path(p: FilePath) -> Option<String> {
    p.into_path().ok().map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
async fn pick_open(app: AppHandle) -> Vec<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Dateien senden").pick_files(move |p| drop(tx.send(p)));
    rx.await.ok().flatten().unwrap_or_default().into_iter().filter_map(to_path).collect()
}

#[tauri::command]
async fn pick_save(app: AppHandle, name: String) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Datei speichern").set_file_name(name);
    if let Ok(dir) = app.path().download_dir() {
        dialog = dialog.set_directory(dir);
    }
    dialog.save_file(move |p| drop(tx.send(p)));
    rx.await.ok().flatten().and_then(to_path)
}

#[tauri::command]
fn autostart(app: AppHandle, set: Option<bool>) -> Result<bool, String> {
    let a = app.autolaunch();
    match set {
        Some(true) => a.enable().map_err(|e| e.to_string())?,
        Some(false) => a.disable().map_err(|e| e.to_string())?,
        None => {}
    }
    a.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn tray_available(tray: State<'_, Tray>) -> bool {
    tray.0
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Meldet neue Nachrichten, solange das Fenster nicht vorne ist.
fn notify(app: &AppHandle, known: &mut HashSet<String>, e: &Event) {
    let Event::Message { message: m } = e else { return };
    // Dasselbe Ereignis kommt auch bei Änderungen, etwa beim Ladefortschritt.
    if m.own || !known.insert(m.id.clone()) {
        return;
    }
    if app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false)) {
        return;
    }
    let title = if m.conv == ALL { format!("{} (an alle)", m.name) } else { m.name.clone() };
    let body = match &m.file {
        Some(f) => format!("Möchte eine Datei schicken: {}", f.name),
        None => m.text.chars().take(200).collect(),
    };
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("Benachrichtigung fehlgeschlagen: {e}");
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    // PARTYCHAT_DATA dient Tests: eigene Daten, mehrere Fenster nebeneinander.
    let test_dir = std::env::var_os("PARTYCHAT_DATA");
    let mut builder = tauri::Builder::default();
    if test_dir.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)));
    }
    builder
        .plugin(tauri_plugin_autostart::Builder::new().arg("--hidden").build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![call, pick_open, pick_save, autostart, tray_available])
        .setup(move |app| {
            let handle = app.handle().clone();
            let dir = match test_dir {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            let core = tauri::async_runtime::block_on(Core::open(&dir, NetConfig::default()))?;
            app.manage(core.clone());

            let hidden = std::env::args().any(|a| a == "--hidden");
            let tray = tray::build(&handle, hidden);
            app.manage(Tray(tray));

            let mut rx = core.subscribe();
            tauri::async_runtime::spawn(async move {
                let mut known = HashSet::new();
                loop {
                    match rx.recv().await {
                        Ok(e) => {
                            notify(&handle, &mut known, &e);
                            let _ = handle.emit("chat", &e);
                        }
                        // Zu viel auf einmal: Die Oberfläche soll den Stand neu laden.
                        Err(RecvError::Lagged(_)) => drop(handle.emit("chat", json!({ "type": "resync" }))),
                        Err(RecvError::Closed) => break,
                    }
                }
            });

            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Party-Chat")
                .inner_size(1040.0, 720.0)
                .min_inner_size(680.0, 440.0)
                .visible(!(hidden && tray))
                .build()?;
            // Nur in Debug-Builds: fernsteuerbar für automatische Tests.
            #[cfg(debug_assertions)]
            if let Ok(js) = std::env::var("PARTYCHAT_EVAL") {
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_secs(4)).await;
                    let _ = window.eval(js);
                });
            }
            #[cfg(not(debug_assertions))]
            drop(window);
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e
                && w.state::<Tray>().0
                && w.state::<Core>().settings().close_to_tray
            {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("Programm lässt sich nicht starten")
        .run(|app, e| {
            if let RunEvent::Exit = e {
                app.state::<Core>().bye();
            }
        });
}
