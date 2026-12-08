//! The Shelf module: a place that keeps files at hand, to open them again or to drag them somewhere.
//!
//! - `items.rs` is the shelf itself, in plain Rust: its rows, its groups, and the file they are kept in.
//! - `office.rs` finds the files open in PowerPoint, Word or Excel, for the button that adds them.
//! - `commands.rs` is what the interface may ask of it.
//!
//! This file says what the module is, and starts it.

use std::{path::Path, sync::Mutex};

use tauri::{AppHandle, Emitter, Manager};

use super::{Module, System};
use crate::storage::Stored;

pub mod commands;
mod items;
pub mod office;

pub const MODULE: Module = Module {
    id: "shelf",
    name: "Shelf",
    about: "A place to put your files while you move them around",
    systems: &[System::MacOs, System::Windows],
};

/// The shelf, shared by the commands. A `Mutex` lets only one of them touch it at a time.
type ShelfState = Mutex<items::Shelf>;

/// Starts the module: from here on there is a shelf to put files on, with the rows and groups it had when Shelf
/// last quit.
/// `data` is the folder its list is kept in.
///
/// When the module does not run this is never called, and nothing of the shelf exists: no list of files, no entry
/// in the tray menu, no panel. The list's file stays as it is.
pub fn start(app: &AppHandle, data: &Path) {
    app.manage(ShelfState::new(items::Shelf::load(data)));

    // The button that adds the files open in an Office app shows only while that app is in front.
    let app = app.clone();
    office::watch(move || front_changed(&app));
}

/// Sent to the panel when another app comes to the front. The page then asks which Office app is, if one.
const FRONT: &str = "shelf-front";

/// Tells the panel that the app in front changed.
pub fn front_changed(app: &AppHandle) {
    let _ = app.emit_to(crate::panel::LABEL, FRONT, ());
}

/// The shelf's own file in the app's data folder, for the settings window's Storage page. It has no button there:
/// a row is taken off the shelf in the panel.
pub fn stored(data: &Path) -> Stored {
    let (rows, groups) = items::kept(data);
    let files = if rows == 1 {
        "1 file".to_owned()
    } else {
        format!("{rows} files")
    };
    Stored {
        file: items::FILE,
        title: "Shelf",
        about: "The files kept on the shelf, and their groups.",
        size: Stored::size_of(data, items::FILE),
        detail: match groups {
            0 => files,
            1 => format!("{files}, 1 group"),
            _ => format!("{files}, {groups} groups"),
        },
        warning: None,
        verb: "",
        large: false,
    }
}

/// Whether the module was started.
pub fn is_running(app: &AppHandle) -> bool {
    app.try_state::<ShelfState>().is_some()
}
