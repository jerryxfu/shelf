//! The tray icon (the menu bar icon on macOS) and its menu.

use tauri::{
    AppHandle, Manager, Rect, Wry,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{panel, settings_window};

pub(crate) const TRAY: &str = "main";
const TOGGLE: &str = "toggle";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// The "Show Shelf" / "Hide Shelf" item, kept so that its text can follow the panel. With it, the name it uses.
struct ToggleItem(MenuItem<Wry>, &'static str);

/// Call it once the modules are started: the menu only has entries for the ones that run.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    // The panel's entry, only when a module shows something in the panel. It is named after that module: "Show
    // Shelf", or "Show Sift" when Sift runs without the shelf.
    if let Some(name) = panel::name(app) {
        let toggle = MenuItem::with_id(app, TOGGLE, toggle_text(false, name), true, None::<&str>)?;
        menu.append_items(&[&toggle, &PredefinedMenuItem::separator(app)?])?;
        app.manage(ToggleItem(toggle, name));
    }
    // Always there: with every module off, this is the way to switch one back on. The shortcut is the usual one for
    // settings. It works while the menu is open.
    menu.append_items(&[
        &MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("CmdOrCtrl+,"))?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, QUIT, "Quit Shelf", true, None::<&str>)?,
    ])?;

    let tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Shelf")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            TOGGLE => panel::toggle(app),
            SETTINGS => {
                // On a thread of its own: this runs on the main thread, where a window must not be made.
                let app = app.clone();
                std::thread::spawn(move || settings_window::open(&app, None));
            }
            QUIT => app.exit(0),
            _ => {}
        });

    // macOS draws a template image in the menu bar's own colour, light or dark. Elsewhere the tray shows the app's icon.
    #[cfg(target_os = "macos")]
    let tray = tray
        .icon(tauri::include_image!("icons/tray-template.png"))
        .icon_as_template(true);
    #[cfg(not(target_os = "macos"))]
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    };

    tray.build(app)?;
    Ok(())
}

/// Makes the menu say what a click will do now. Does nothing when the menu has no entry for the panel.
pub fn sync(app: &AppHandle) {
    if let Some(item) = app.try_state::<ToggleItem>() {
        let _ = item.0.set_text(toggle_text(panel::is_open(app), item.1));
    }
}

/// Where the icon is on screen, for the panel to open next to it. `None` where the system does not say (Linux).
pub fn rect(app: &AppHandle) -> Option<Rect> {
    app.tray_by_id(TRAY)?.rect().ok()?
}

/// What the panel's entry says now, for the test aid to read. `None` when the menu has no such entry.
#[cfg(feature = "dev-control")]
pub fn toggle_label(app: &AppHandle) -> Option<String> {
    app.try_state::<ToggleItem>()?.0.text().ok()
}

fn toggle_text(open: bool, name: &str) -> String {
    format!("{} {name}", if open { "Hide" } else { "Show" })
}
