//! What the interface can ask the core itself to do. A module's own commands are in its folder.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{
    DataDir,
    modules::{self, Module, ai, shelf, sift},
    panel,
    theme::{self, Theme},
};

#[tauri::command]
pub fn panel_hide(app: AppHandle) -> tauri::Result<()> {
    // Later, on the main thread: hiding destroys the web view this call came from.
    let handle = app.clone();
    app.run_on_main_thread(move || panel::hide(&handle))
}

/// The tab the panel was asked to show, by its module's id. `None` most of the time: the page then shows the tab used
/// last. The page asks as it starts, and when it is told that a tab was asked for.
#[tauri::command]
pub fn panel_asked_tab(app: AppHandle) -> Option<&'static str> {
    panel::take_asked(&app)
}

/// A module that runs, as the interface needs it: `id` to know which view to show, `name` to label it.
#[derive(Serialize)]
pub struct Running {
    id: &'static str,
    name: &'static str,
}

/// The modules that run and have a view in the panel, in the order the interface shows them.
#[tauri::command]
pub fn modules_running(app: AppHandle) -> Vec<Running> {
    let running = modules::ALL.iter().filter(|module| is_running(&app, module));
    running
        .map(|module| Running {
            id: module.id,
            name: module.name,
        })
        .collect()
}

/// Whether a module was started.
pub fn is_running(app: &AppHandle, module: &Module) -> bool {
    match module.id {
        id if id == shelf::MODULE.id => shelf::is_running(app),
        id if id == sift::MODULE.id => sift::is_running(app),
        id if id == ai::MODULE.id => ai::is_running(app),
        _ => false,
    }
}

/// The theme for light mode and for dark mode, read from the settings file now. The page asks each time a window
/// opens, and each time the settings change.
#[tauri::command(async)]
pub fn panel_theme(app: AppHandle) -> Theme {
    theme::load(&app.state::<DataDir>().0)
}
