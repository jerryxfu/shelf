//! Shelf's core: the tray icon, the panel, the settings and their window, the action log, and the modules. The interface is the web
//! page in `../src`.
//!
//! This file is the glue: it reads the settings, starts the modules that run, and hands everything to Tauri. The
//! logic is in the other files.

mod commands;
#[cfg(feature = "dev-control")]
mod dev;
mod log;
mod modules;
mod names;
mod notify;
mod panel;
mod preview;
mod reveal;
#[cfg(test)]
mod scratch;
mod settings;
mod settings_window;
mod storage;
mod theme;
mod tray;
mod whole;

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use tauri::{App, AppHandle, Manager};

use crate::{
    log::ActionLog,
    modules::{System, ai, shelf, sift},
    settings::{Loaded, Settings},
};

/// The folder Shelf keeps its own files in, for the commands that need it.
struct DataDir(PathBuf);

pub fn run() {
    let builder = tauri::Builder::default().plugin(tauri_plugin_drag::init());
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());

    builder
        .manage(panel::Open::default())
        .manage(panel::Asked::default())
        // Fixed when the app is compiled: a module that is off keeps its commands, and they answer with an error.
        .invoke_handler(tauri::generate_handler![
            commands::panel_hide,
            commands::panel_asked_tab,
            commands::modules_running,
            commands::panel_theme,
            settings_window::settings_open,
            settings_window::settings_general,
            settings_window::settings_set_module,
            settings_window::settings_set_theme,
            settings_window::settings_need_a_look,
            settings_window::settings_pick_folder,
            settings_window::app_restart,
            settings_window::storage_files,
            settings_window::storage_clear,
            settings_window::storage_show,
            shelf::commands::shelf_items,
            shelf::commands::shelf_add,
            shelf::commands::shelf_remove,
            shelf::commands::shelf_open,
            shelf::commands::shelf_preview,
            shelf::commands::shelf_show,
            shelf::commands::shelf_keep_as_group,
            shelf::commands::shelf_move,
            shelf::commands::shelf_move_to_new_group,
            shelf::commands::shelf_rename_group,
            shelf::commands::shelf_fold_group,
            shelf::commands::shelf_remove_group,
            shelf::commands::shelf_restore_group,
            shelf::commands::shelf_open_group,
            shelf::commands::shelf_front_app,
            shelf::commands::shelf_add_open,
            sift::commands::sift_list,
            sift::commands::sift_in_view,
            sift::commands::sift_file,
            sift::commands::sift_filed_unseen,
            sift::commands::sift_undo,
            sift::commands::sift_skip,
            sift::commands::sift_unskip,
            sift::commands::sift_hide,
            sift::commands::sift_hide_older,
            sift::commands::sift_unhide,
            sift::commands::sift_show,
            sift::commands::sift_show_filed,
            sift::commands::sift_preview,
            sift::commands::sift_settings,
            sift::commands::sift_set_folders,
            sift::commands::sift_add_folders,
            sift::commands::sift_set_watched,
            sift::commands::sift_set_hide_days,
            sift::commands::sift_set_notify,
            sift::commands::sift_set_auto_move,
            sift::commands::sift_try_model,
            sift::commands::sift_model_tally,
            ai::commands::ai_settings,
            ai::commands::ai_set_server,
            ai::commands::ai_set_model,
            ai::commands::ai_set_sift,
        ])
        .setup(|app| {
            // No Dock icon and no menu bar of its own: Shelf lives in the menu bar's icons. `Info.plist` says the
            // same for the packaged app, so that no Dock icon flashes while it starts.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let data = data_dir(app)?;
            let (settings, problem) = load_settings(&data);
            // One log for all modules, behind a `Mutex` so that one of them at a time moves files.
            app.manage(Mutex::new(ActionLog::new(&data)));
            // Before the modules: Sift asks for the folder as it starts.
            app.manage(DataDir(data.clone()));
            // Before the modules too: Sift may ask for the dot on the tray icon before the icon exists.
            app.manage(tray::Marked::default());
            start_modules(app.handle(), &settings, &data, problem.as_deref());

            // After the modules: the menu only has entries for the ones that run.
            tray::create(app.handle())?;

            #[cfg(feature = "dev-control")]
            dev::start(app.handle());

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Shelf could not start")
        .run(|_app, event| {
            // Closing the last window is not quitting: Shelf stays in the tray. A real exit (the menu's Quit) has a
            // code.
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}

/// Where Shelf keeps its own files, the settings and the action log: the system's folder for app data.
fn data_dir(app: &App) -> tauri::Result<PathBuf> {
    // A test can send Shelf to a scratch folder, so that it never touches the real settings.
    #[cfg(feature = "dev-control")]
    if let Some(dir) = dev::data_dir() {
        return Ok(dir);
    }
    app.path().app_data_dir()
}

/// Reads the settings. Whatever is wrong with the file, Shelf still starts. When the file could not be read, the
/// second value says why, for a module to tell the person.
fn load_settings(dir: &Path) -> (Settings, Option<String>) {
    let mut settings = match settings::load(dir) {
        Loaded::Found(settings) => settings,
        Loaded::Missing => Settings::default(),
        Loaded::Unreadable(problem) => {
            // The file is left alone, and nothing is written over it.
            eprintln!(
                "could not read {} in {}, so the default settings are used: {problem}",
                settings::FILE,
                dir.display()
            );
            return (modules::default_settings(), Some(problem));
        }
    };
    // On the first start no module is listed, and after an update a new one may be missing. The same goes for the
    // theme. The file is written then, and only then, so that it always shows what there is to set.
    let modules_added = modules::list_missing(&mut settings);
    let theme_added = theme::list_missing(&mut settings);
    if (modules_added || theme_added)
        && let Err(error) = settings.save(dir)
    {
        eprintln!("could not write the settings in {}: {error}", dir.display());
    }
    (settings, None)
}

/// Starts the modules that run. One that is off, or that does not support this system, is skipped: it starts nothing.
fn start_modules(app: &AppHandle, settings: &Settings, data: &Path, settings_problem: Option<&str>) {
    let system = System::current();

    if shelf::MODULE.runs(system, settings) {
        shelf::start(app, data);
    }
    // Before Sift, which asks it for a model at its first look.
    if ai::MODULE.runs(system, settings) {
        ai::start(app);
    }
    if sift::MODULE.runs(system, settings) {
        sift::start(app, settings, data, settings_problem);
    }
}
