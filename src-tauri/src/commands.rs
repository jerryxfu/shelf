//! What the interface can ask the core itself to do. A module's own commands are in its folder.

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::{
    DataDir,
    modules::{Module, shelf, sift},
    panel, reveal, settings,
    theme::{self, Theme},
};

#[tauri::command]
pub fn panel_hide(app: AppHandle) -> tauri::Result<()> {
    // Later, on the main thread: hiding destroys the web view this call came from.
    let handle = app.clone();
    app.run_on_main_thread(move || panel::hide(&handle))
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
    let running = |module: &Module, runs: bool| {
        runs.then_some(Running {
            id: module.id,
            name: module.name,
        })
    };
    [
        running(&shelf::MODULE, shelf::is_running(&app)),
        running(&sift::MODULE, sift::is_running(&app)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The panel's theme for light mode and for dark mode, read from the settings file now: a change by hand shows the
/// next time the panel opens.
#[tauri::command(async)]
pub fn panel_theme(app: AppHandle) -> Theme {
    theme::load(&app.state::<DataDir>().0)
}

/// Shows the settings file in Finder, or in Explorer on Windows, for the person to open and edit. Until there is a
/// settings window, this is how someone finds the file.
#[tauri::command(async)]
pub fn settings_show(app: AppHandle) -> Result<(), String> {
    let file = app.state::<DataDir>().0.join(settings::FILE);
    reveal::show(&file).map_err(|error| format!("Shelf could not show {}: {error}", file.display()))
}
