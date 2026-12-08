//! The settings window, and what its pages ask the core. Sift's page asks Sift: `modules/sift/commands.rs`.
//!
//! A window of its own, not a view in the panel: the panel does not take the keyboard, and settings need typing. It
//! is made when opened and is gone when closed, like the panel. It loads the same page as the panel does. The page
//! looks at which window it is in, and draws the settings (`src/main.tsx`).
//!
//! Nothing here keeps a setting in memory. Each change goes to the settings file at once, and each page reads the
//! file again when it shows.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::{
    DataDir,
    commands::is_running,
    log::{self, ActionLog},
    modules::{self, System, shelf, sift},
    reveal,
    settings::{self, Loaded},
    storage::{self, Stored},
    theme::{self, Theme},
};

pub const LABEL: &str = "settings";

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 480.0;

/// Sent to every window when a setting was changed. The panel takes the new theme and looks at its lists again.
pub const CHANGED: &str = "settings-changed";
/// Sent to every window when the action log was cleared: the moves it listed can no longer be undone.
const LOG_CLEARED: &str = "log-cleared";
/// Sent to the settings window when it is already open and is asked for again with a page to show.
const PAGE: &str = "settings-page";

/// Opens the window, or brings it to the front when it is open. `page` is the page to show: "general", "sift", "ai"
/// or "storage". Without one, it is the page that showed last.
///
/// Not to be called on the main thread: on Windows, making a window there can lock the app.
pub fn open(app: &AppHandle, page: Option<&str>) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Some(page) = page {
            let _ = app.emit_to(LABEL, PAGE, page);
        }
        let _ = window.unminimize();
        let _ = window.set_focus();
    } else if let Err(error) = create(app, page) {
        eprintln!("could not open the settings window: {error}");
    }
}

fn create(app: &AppHandle, page: Option<&str>) -> tauri::Result<()> {
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Shelf Settings")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .maximizable(false)
        .center();
    if let Some(page) = page {
        // Read by the page as it starts (`src/settings/Settings.tsx`).
        let page = serde_json::to_string(page)?;
        builder = builder.initialization_script(format!("window.__SHELF_SETTINGS_PAGE__ = {page};"));
    }
    let window = platform(builder).build()?;
    // Shelf has no Dock icon, so it is rarely the app in front. A new window alone would open behind the app in
    // use, or in front of it without the keyboard.
    let _ = window.set_focus();
    Ok(())
}

/// On macOS the page goes all the way to the top, with the three round buttons over its sidebar, and the system's
/// own material shows behind it, as for the panel. A theme paints over it.
#[cfg(target_os = "macos")]
fn platform<'a>(
    builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    use tauri::{
        LogicalPosition, TitleBarStyle,
        window::{Effect, EffectState, EffectsBuilder},
    };

    builder
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        // The buttons are centred in the 44 points the page leaves free at the top of its sidebar
        // (`$top` in `src/settings/Settings.scss`).
        .traffic_light_position(LogicalPosition::new(14.0, 30.0))
        .transparent(true)
        .effects(
            EffectsBuilder::new()
                .effect(Effect::Popover)
                .state(EffectState::Active)
                .build(),
        )
}

/// Elsewhere: the system's normal title bar, and the page paints its own background.
#[cfg(not(target_os = "macos"))]
fn platform<'a>(
    builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    builder
}

/// Opens the settings window: the gear in the panel, and the button in the Sift tab when Sift cannot start.
#[tauri::command(async)]
pub fn settings_open(app: AppHandle, page: Option<String>) {
    open(&app, page.as_deref());
}

/// What the General page shows.
#[derive(Serialize)]
pub struct General {
    /// The modules this system supports, in the order the interface shows them.
    modules: Vec<Switch>,
    theme: Theme,
    /// Why the settings file cannot be read, when it cannot. Nothing can be changed until it is fixed by hand.
    problem: Option<String>,
}

/// A module and its switch.
#[derive(Serialize)]
struct Switch {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    /// What the settings file says. It counts from the next start.
    on: bool,
    /// Whether the module runs now. When that is not what the file says, the page offers to restart.
    running: bool,
}

#[tauri::command(async)]
pub fn settings_general(app: AppHandle) -> General {
    let (settings, problem) = match settings::load(data(&app)) {
        Loaded::Found(settings) => (settings, None),
        Loaded::Missing => (modules::default_settings(), None),
        Loaded::Unreadable(problem) => (
            modules::default_settings(),
            Some(format!("{} could not be read: {problem}.", settings::FILE)),
        ),
    };
    let system = System::current();
    let supported = modules::ALL.iter().filter(|module| module.supports(system));
    General {
        modules: supported
            .map(|module| Switch {
                id: module.id,
                name: module.name,
                about: module.about,
                on: settings.is_on(module.id),
                running: is_running(&app, module),
            })
            .collect(),
        theme: settings.own(theme::KEY).unwrap_or_default(),
        problem,
    }
}

/// Switches a module on or off in the settings file. It starts or stops at the next start of Shelf.
#[tauri::command(async)]
pub fn settings_set_module(app: AppHandle, id: String, on: bool) -> Result<General, String> {
    if modules::ALL.iter().all(|module| module.id != id) {
        return Err(format!("Shelf has no module called {id}."));
    }
    change(&app, |settings| {
        settings.modules.insert(id, on);
        Ok(())
    })
}

/// Sets the theme for light mode and for dark mode.
#[tauri::command(async)]
pub fn settings_set_theme(app: AppHandle, theme: Theme) -> Result<General, String> {
    change(&app, |settings| settings.set_own(theme::KEY, &theme))
}

/// Changes the settings file, tells every window, and answers with the General page as it is now.
fn change(
    app: &AppHandle,
    change: impl FnOnce(&mut settings::Settings) -> std::io::Result<()>,
) -> Result<General, String> {
    settings::update(data(app), change)
        .map_err(|error| format!("Shelf could not write {}: {error}", settings::FILE))?;
    let _ = app.emit(CHANGED, ());
    Ok(settings_general(app.clone()))
}

/// Quits Shelf and starts it again, for a module switched on or off to count.
#[tauri::command]
pub fn app_restart(app: AppHandle) {
    app.request_restart();
}

/// The pages that have something for the person to look at, by id: "sift", when a folder on its list is not there,
/// and "storage", when a file that can be cleared has grown large. The gear in the panel and the page's name in the
/// window's sidebar get an orange dot.
#[tauri::command(async)]
pub fn settings_need_a_look(app: AppHandle) -> Vec<&'static str> {
    let mut pages = Vec::new();
    if sift::needs_a_look(&app) {
        pages.push(sift::MODULE.id);
    }
    if storage::needs_a_look(data(&app), &[log::FILE, sift::STORED_FILE]) {
        pages.push("storage");
    }
    pages
}

/// Asks the person for a folder, with the system's own picker, as a sheet on the window that asks. `None` when they
/// cancel.
///
/// `async fn`, unlike the other commands: the picker hands back a value to wait for, and the main thread stays free
/// meanwhile.
#[tauri::command]
pub async fn settings_pick_folder(window: WebviewWindow) -> Option<PathBuf> {
    let picking = {
        let (send, receive) = std::sync::mpsc::channel();
        let parent = window.clone();
        // macOS only lets the main thread put a picker on screen.
        let asked = window.run_on_main_thread(move || {
            let dialog = rfd::AsyncFileDialog::new()
                .set_title("Choose a folder")
                .set_parent(&parent);
            let _ = send.send(dialog.pick_folder());
        });
        asked.ok()?;
        receive.recv().ok()?
    };
    picking.await.map(|folder| folder.path().to_path_buf())
}

/// What the Storage page shows.
#[derive(Serialize)]
pub struct Storage {
    /// The folder the files are in, with `~` for the home folder.
    folder: String,
    files: Vec<Stored>,
}

#[tauri::command(async)]
pub fn storage_files(app: AppHandle) -> Storage {
    let data = data(&app);
    let home = app.path().home_dir().ok();
    let log = app.state::<std::sync::Mutex<ActionLog>>();
    Storage {
        folder: match home.and_then(|home| data.strip_prefix(home).ok().map(Path::to_path_buf)) {
            Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
            None => data.display().to_string(),
        },
        files: vec![
            storage::log(&log.lock().unwrap(), data),
            shelf::stored(data),
            sift::stored(data),
            storage::settings(data),
        ],
    }
}

/// Clears one of Shelf's own files: the action log, or Sift's list of files put aside. For the settings file, resets
/// the settings: the file is kept under another name. The page has shown what that does first.
#[tauri::command(async)]
pub fn storage_clear(app: AppHandle, file: String) -> Result<Storage, String> {
    let cleared = if file == log::FILE {
        let cleared = app.state::<std::sync::Mutex<ActionLog>>().lock().unwrap().clear();
        let _ = app.emit(LOG_CLEARED, ());
        cleared
    } else if file == sift::STORED_FILE {
        sift::clear_stored(&app)
    } else if file == settings::FILE {
        let reset = settings::reset(data(&app));
        // Sift goes by the settings as they are now, with no restart.
        sift::reload(&app);
        reset
    } else {
        return Err(format!("{file} is not a file Shelf clears."));
    };
    // The panel looks at its lists again: files put aside are back.
    let _ = app.emit(CHANGED, ());
    let verb = if file == settings::FILE { "reset" } else { "clear" };
    cleared.map_err(|error| format!("Shelf could not {verb} {file}: {error}"))?;
    Ok(storage_files(app))
}

/// Shows Shelf's own files in Finder, or in Explorer on Windows: the data folder, with the settings file selected.
#[tauri::command(async)]
pub fn storage_show(app: AppHandle) -> Result<(), String> {
    let file = data(&app).join(settings::FILE);
    reveal::show(&file).map_err(|error| format!("Shelf could not show {}: {error}", file.display()))
}

fn data(app: &AppHandle) -> &Path {
    &app.state::<DataDir>().inner().0
}
