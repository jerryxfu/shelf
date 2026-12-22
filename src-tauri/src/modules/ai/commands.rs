//! What the interface can ask the AI module: its page of the settings window. A thin layer over `config.rs` and
//! `model.rs`.
//!
//! These work with the module off too: the server can be set before the module is switched on.
//!
//! `command(async)` runs a command away from the main thread: each of them waits for the model server.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::{
    config::{self, Config},
    http, model,
};
use crate::{DataDir, settings_window};

/// What the AI page shows.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// Why the module's part of the settings cannot be read, when it cannot. Nothing can be changed here until the
    /// file is fixed by hand.
    problem: Option<String>,
    /// The model server's address.
    server: String,
    /// Whether that address is another machine: the text of files then leaves this one.
    elsewhere: bool,
    /// The model to ask. Empty: the one that is loaded, or else the first of `models`.
    model: String,
    /// Whether Sift asks the model.
    sift: bool,
    /// The models the server offers. Empty when it does not answer.
    models: Vec<String>,
    /// Why the server gave no list, in one line. `None` when it answers.
    trouble: Option<String>,
}

/// The page, with what the server answers now.
#[tauri::command(async)]
pub fn ai_settings(app: AppHandle) -> Page {
    let Config { server, model, sift } = match config::load(data(&app)) {
        Ok(config) => config,
        Err(problem) => {
            return Page {
                problem: Some(problem),
                ..Page::default()
            };
        }
    };
    let (models, trouble) = match model::models(&server) {
        Ok(models) => (models, None),
        Err(error) => (Vec::new(), Some(why(&error))),
    };
    Page {
        problem: None,
        elsewhere: http::is_elsewhere(&server),
        server,
        model,
        sift,
        models,
        trouble,
    }
}

/// Sets the model server's address. An empty one is LM Studio's own again.
#[tauri::command(async)]
pub fn ai_set_server(app: AppHandle, server: String) -> Result<Page, String> {
    let server = match server.trim().trim_end_matches('/') {
        "" => config::DEFAULT_SERVER,
        server => server,
    };
    change(&app, |config| {
        // A model's name means nothing on another server.
        if config.server != server {
            config.model = String::new();
        }
        config.server = server.to_owned();
    })
}

/// Sets the model to ask, by its name on the server. An empty name leaves the choice to the server.
#[tauri::command(async)]
pub fn ai_set_model(app: AppHandle, model: String) -> Result<Page, String> {
    change(&app, |config| config.model = model.trim().to_owned())
}

/// Sets whether Sift asks the model for a folder when a file's name gives none.
#[tauri::command(async)]
pub fn ai_set_sift(app: AppHandle, on: bool) -> Result<Page, String> {
    change(&app, |config| config.sift = on)
}

/// Changes the module's settings, tells every window, and answers with the page as it is now.
fn change(app: &AppHandle, edit: impl FnOnce(&mut Config)) -> Result<Page, String> {
    config::change(data(app), edit)?;
    // The panel looks again: Sift asks the model it now has.
    let _ = app.emit(settings_window::CHANGED, ());
    Ok(ai_settings(app.clone()))
}

/// Why the server gave no answer, for the page. Short: the address is on the line above it.
pub fn why(error: &http::Error) -> String {
    match error {
        http::Error::NoAnswer => "No answer at this address.".to_owned(),
        other => other.to_string(),
    }
}

fn data(app: &AppHandle) -> &std::path::Path {
    &app.state::<DataDir>().inner().0
}
