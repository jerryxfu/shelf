//! Shelf's own files, for the settings window's Storage page: what each one is, how big it is, and what clearing it
//! does. They are all in the app's data folder.
//!
//! Plain Rust: nothing here knows about Tauri.

use std::{fs, path::Path};

use serde::Serialize;

use crate::{
    log::{self, ActionLog},
    settings,
};

/// One of Shelf's own files, as the page shows it.
#[derive(Debug, Serialize)]
pub struct Stored {
    /// Its name in the data folder. The page names the file by it.
    pub file: &'static str,
    pub title: &'static str,
    /// What it is for, in one line.
    pub about: &'static str,
    /// In bytes. 0 when the file is not there.
    pub size: u64,
    /// What is in it, in a few words. May be empty.
    pub detail: String,
    /// What clearing it does, for the person to read first. `None` for a file that is not cleared from the window.
    pub warning: Option<String>,
}

impl Stored {
    /// The size of a file of the data folder, in bytes. 0 when it is not there.
    pub fn size_of(data: &Path, file: &str) -> u64 {
        fs::metadata(data.join(file)).map_or(0, |file| file.len())
    }
}

/// The action log. Clearing it gives up Undo for the moves it lists.
pub fn log(log: &ActionLog, data: &Path) -> Stored {
    // An undo is a line too, but not a move to count.
    let moves = log.actions().map_or(0, |actions| {
        actions.iter().filter(|action| action.undoes.is_none()).count()
    });
    Stored {
        file: log::FILE,
        title: "Action log",
        about: "Every move Shelf made. Undo needs it.",
        size: Stored::size_of(data, log::FILE),
        detail: if moves == 1 {
            "1 move".to_owned()
        } else {
            format!("{moves} moves")
        },
        warning: Some(if moves == 1 {
            "The move in it can no longer be undone. The file stays where it is.".to_owned()
        } else {
            format!("The {moves} moves in it can no longer be undone. The files stay where they are.")
        }),
    }
}

/// The settings file. It is not cleared from the window: the window is how it is changed.
pub fn settings(data: &Path) -> Stored {
    Stored {
        file: settings::FILE,
        title: "Settings",
        about: "Everything this window sets.",
        size: Stored::size_of(data, settings::FILE),
        detail: String::new(),
        warning: None,
    }
}
