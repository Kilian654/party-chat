//! Symbol im Infobereich: Linksklick öffnet das Fenster, Rechtsklick zeigt das Menü.

use crate::show;
use tauri::AppHandle;

/// Legt das Symbol an. False, wenn es keinen Infobereich gibt.
/// `wait`: Beim Autostart kann der Infobereich noch fehlen, dann erscheint das Symbol später.
#[cfg(target_os = "linux")]
pub fn build(app: &AppHandle, wait: bool) -> bool {
    use ksni::{Icon, MenuItem, TrayMethods, menu::StandardItem};

    struct Tray {
        app: AppHandle,
        icon: Vec<Icon>,
    }
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "party-chat".into()
        }
        fn title(&self) -> String {
            "Party-Chat".into()
        }
        fn icon_pixmap(&self) -> Vec<Icon> {
            self.icon.clone()
        }
        fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
            show(&self.app);
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            let item = |label: &str, run: fn(&AppHandle)| {
                StandardItem { label: label.into(), activate: Box::new(move |t: &mut Self, _| run(&t.app)), ..Default::default() }.into()
            };
            vec![item("Öffnen", show), item("Beenden", |app| app.exit(0))]
        }
    }

    let icon = app.default_window_icon().map(|i| Icon {
        width: i.width() as i32,
        height: i.height() as i32,
        // RGBA nach ARGB
        data: i.rgba().chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect(),
    });
    let tray = Tray { app: app.clone(), icon: icon.into_iter().collect() };
    match tauri::async_runtime::block_on(tray.assume_sni_available(wait).spawn()) {
        Ok(handle) => {
            // Das Symbol soll bis zum Beenden bleiben.
            std::mem::forget(handle);
            true
        }
        Err(e) => {
            log::warn!("Kein Symbol im Infobereich: {e}");
            false
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn build(app: &AppHandle, _wait: bool) -> bool {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let build = || {
        let menu = Menu::with_items(
            app,
            &[
                &MenuItem::with_id(app, "show", "Öffnen", true, None::<&str>)?,
                &MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?,
            ],
        )?;
        let mut tray = TrayIconBuilder::with_id("main")
            .tooltip("Party-Chat")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "show" => show(app),
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    show(tray.app_handle());
                }
            });
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
        tray.build(app).map(|_| ())
    };
    build().inspect_err(|e: &tauri::Error| log::warn!("Kein Symbol im Infobereich: {e}")).is_ok()
}
