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

/// From this size on, in bytes, a file that can be cleared is large: the page says so in orange, and "Storage" gets
/// an orange dot. 1 MB is about 5,000 moves in the action log.
const LARGE: u64 = 1024 * 1024;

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
    /// What its button does, for the person to read first. `None` for a file with no button.
    pub warning: Option<String>,
    /// The word on its button: "Clear", or "Reset" for the settings.
    pub verb: &'static str,
    /// Whether it has grown large enough to say so. Never for the settings.
    pub large: bool,
}

impl Stored {
    /// The size of a file of the data folder, in bytes. 0 when it is not there.
    pub fn size_of(data: &Path, file: &str) -> u64 {
        fs::metadata(data.join(file)).map_or(0, |file| file.len())
    }
}

/// Whether a file of this size is large, for one that can be cleared.
pub fn is_large(size: u64) -> bool {
    size >= LARGE
}

/// Whether one of these files of the data folder is large: the files that can be cleared, by name. Only their sizes
/// are read.
pub fn needs_a_look(data: &Path, files: &[&str]) -> bool {
    files.iter().any(|file| is_large(Stored::size_of(data, file)))
}

/// The action log. Clearing it gives up Undo for the moves it lists.
pub fn log(log: &ActionLog, data: &Path) -> Stored {
    // An undo is a line too, but not a move to count.
    let moves = log.actions().map_or(0, |actions| {
        actions.iter().filter(|action| action.undoes.is_none()).count()
    });
    let size = Stored::size_of(data, log::FILE);
    Stored {
        file: log::FILE,
        title: "Action log",
        about: "Every move Shelf made. Needed to undo.",
        size,
        large: is_large(size),
        detail: if moves == 1 {
            "1 move".to_owned()
        } else {
            format!("{moves} moves")
        },
        warning: Some(if moves == 1 {
            "The move in this log can no longer be undone. The file stays where it is.".to_owned()
        } else {
            format!("The {moves} moves in this log can no longer be undone. The files stay where they are.")
        }),
        verb: "Clear",
    }
}

/// The settings file. Its button resets the settings: the file is kept under another name.
pub fn settings(data: &Path) -> Stored {
    Stored {
        file: settings::FILE,
        title: "Settings",
        about: "App settings.",
        size: Stored::size_of(data, settings::FILE),
        detail: String::new(),
        warning: Some(format!(
            "Start again with empty settings. The settings as they are now are kept as {}.",
            settings::OLD
        )),
        verb: "Reset",
        large: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn a_file_that_can_be_cleared_needs_a_look_from_one_megabyte_on() {
        let scratch = Scratch::new("storage-large");
        let files = [log::FILE, "sift-aside.json"];
        fs::write(scratch.dir().join(log::FILE), vec![b'.'; 1024 * 1024 - 1]).unwrap();
        // The settings file is not one of them, however big.
        fs::write(scratch.dir().join(settings::FILE), vec![b'.'; 2 * 1024 * 1024]).unwrap();
        assert!(!needs_a_look(scratch.dir(), &files));

        fs::write(scratch.dir().join("sift-aside.json"), vec![b'.'; 1024 * 1024]).unwrap();
        assert!(needs_a_look(scratch.dir(), &files));
    }
}
