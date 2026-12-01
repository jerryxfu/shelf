//! The AI module: gives the other modules a model to ask. The model runs on this machine, in an app of its own such
//! as LM Studio or Ollama, and Shelf talks to that app's local server.
//!
//! - `config.rs` is the module's own part of the settings file: the server's address, the model, who may ask.
//! - `http.rs` sends one request over plain HTTP, with Rust's standard library alone.
//! - `model.rs` asks a model a question, and lists the models a server offers.
//! - `commands.rs` is what the interface may ask: the AI page of the settings window.
//!
//! All but the last are plain Rust. This file says what the module is, starts it, and hands a model to the modules
//! that ask.
//!
//! The module is optional. Off, or with no server running, the others work as they do without it: asking costs a
//! refused connection, and nothing shows. What a module asks, and what it does with the answer, is that module's
//! own: Sift's question is in `sift/guess.rs`.

use tauri::{AppHandle, Manager};

use super::{Module, System};
use crate::DataDir;

pub mod commands;
mod config;
pub mod http;
pub mod model;

pub use model::{Model, Question};

pub const MODULE: Module = Module {
    id: "ai",
    name: "AI",
    about: "Guesses a file's folder with a model that runs on this computer",
    systems: &[System::MacOs, System::Windows],
};

/// Says that the module was started. It keeps nothing else while it runs: the settings are read at each question,
/// so a change in the settings window counts at once.
struct Running;

/// Starts the module: from here on the other modules get a model when they ask for one.
///
/// When the module does not run this is never called, and nobody gets a model.
pub fn start(app: &AppHandle) {
    app.manage(Running);
}

/// Whether the module was started.
pub fn is_running(app: &AppHandle) -> bool {
    app.try_state::<Running>().is_some()
}

/// The model Sift may ask. `None` when the module does not run, when Sift's switch on the AI page is off, or when
/// the settings cannot be read.
pub fn for_sift(app: &AppHandle) -> Option<Model> {
    if !is_running(app) {
        return None;
    }
    let config = config::load(&app.state::<DataDir>().0).ok()?;
    config.sift.then_some(Model {
        server: config.server,
        name: config.model,
    })
}

/// The model the settings name, whether or not the module runs: for the "Try" button of the AI page, which is there
/// to check the server before anything relies on it. The error is one plain line.
pub fn configured(app: &AppHandle) -> Result<Model, String> {
    let config = config::load(&app.state::<DataDir>().0)?;
    Ok(Model {
        server: config.server,
        name: config.model,
    })
}
