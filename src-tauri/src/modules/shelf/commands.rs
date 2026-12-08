//! What the interface can ask the shelf to do. A thin layer: the logic is in `items.rs`.
//!
//! `command(async)` runs a command away from the main thread, which draws the tray and the panel. A row can be kept
//! for months, and its file may be on a disk that is slow to answer, or in a folder kept in the cloud.
//!
//! Tauri fixes the list of commands when the app is compiled, so these exist even when the module is off. They then
//! answer with an error, which the page gets as a rejected promise.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, ipc::Response};

use super::{
    MODULE, ShelfState,
    items::{Listing, Shelf},
    office::{self, App, Place, Refused},
};
use crate::{preview, reveal};

/// What is on the shelf now. Every file is looked at again first: a row whose file is gone says so.
#[tauri::command(async)]
pub fn shelf_items(app: AppHandle) -> Result<Listing, String> {
    with_shelf(&app, |shelf| {
        shelf.refresh();
        shelf.listing()
    })
}

/// Puts dropped files on the shelf: in the group with this id, when they were dropped on its card, or with no
/// group.
#[tauri::command(async)]
pub fn shelf_add(app: AppHandle, paths: Vec<PathBuf>, group: Option<u64>) -> Result<Listing, String> {
    change(&app, |shelf| match group {
        Some(group) => shelf.add_to_group(paths, group),
        None => shelf.add(paths),
    })
}

/// Takes a row off the shelf. The file stays where it is.
#[tauri::command(async)]
pub fn shelf_remove(app: AppHandle, id: u64) -> Result<Listing, String> {
    change(&app, |shelf| shelf.remove(id))
}

/// Opens a row's file in its default app, as a double click in Finder does. An error when it did not open: the
/// line the panel then shows.
#[tauri::command(async)]
pub fn shelf_open(app: AppHandle, id: u64) -> Result<(), String> {
    let file = path_of(&app, id)?;
    reveal::open(&file).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("Could not find {}.", name_of(&file)),
        _ => format!("Could not open {}.", name_of(&file)),
    })
}

/// Shows a row's file in Finder, or in Explorer, selected in its folder.
#[tauri::command(async)]
pub fn shelf_show(app: AppHandle, id: u64) -> Result<(), String> {
    let file = path_of(&app, id)?;
    reveal::show(&file).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("Could not find {}.", name_of(&file)),
        _ => format!("Could not show {}.", name_of(&file)),
    })
}

/// A row's picture as Finder shows it, as the bytes of a PNG. `scale` is the screen's pixels per point.
///
/// An error when there is none, as on Windows for now: the page then draws a plain icon.
#[tauri::command(async)]
pub fn shelf_preview(app: AppHandle, id: u64, scale: f64) -> Result<Response, String> {
    let file = path_of(&app, id)?;
    preview::in_row(&file, scale)
        .map(Response::new)
        .ok_or_else(|| "No picture for this file.".to_owned())
}

/// Makes a group, under this name, of the rows with no group. It goes first among the groups.
#[tauri::command(async)]
pub fn shelf_keep_as_group(app: AppHandle, name: String) -> Result<Listing, String> {
    change(&app, |shelf| shelf.keep_as_group(&name))
}

/// Moves a row to the end of the group with this id, or with no `group` to the end of the rows with no group.
#[tauri::command(async)]
pub fn shelf_move(app: AppHandle, id: u64, group: Option<u64>) -> Result<Listing, String> {
    change(&app, |shelf| shelf.move_row(id, group))
}

/// What [`shelf_move_to_new_group`] answers: the shelf as it is now, and the id of the group it made, so that the
/// page can ask for its name.
#[derive(Serialize)]
pub struct Made {
    shelf: Listing,
    group: u64,
}

/// Makes a group of one row, first among the groups. It is named "New group" until the page gives it a name.
#[tauri::command(async)]
pub fn shelf_move_to_new_group(app: AppHandle, id: u64) -> Result<Made, String> {
    with_shelf(&app, |shelf| {
        let group = shelf.move_to_new_group(id)?;
        Some(Made {
            shelf: shelf.listing(),
            group,
        })
    })?
    .ok_or_else(|| "This file is no longer on the shelf.".to_owned())
}

/// Gives a group another name. An empty name changes nothing.
#[tauri::command(async)]
pub fn shelf_rename_group(app: AppHandle, id: u64, name: String) -> Result<Listing, String> {
    change(&app, |shelf| shelf.rename_group(id, &name))
}

/// Folds a group's rows away, or shows them again. Kept in the core, so that a group is as it was when the panel
/// opens again.
#[tauri::command(async)]
pub fn shelf_fold_group(app: AppHandle, id: u64, folded: bool) -> Result<Listing, String> {
    change(&app, |shelf| shelf.fold_group(id, folded))
}

/// Takes a group and its rows off the shelf. The files stay where they are.
#[tauri::command(async)]
pub fn shelf_remove_group(app: AppHandle, id: u64) -> Result<Listing, String> {
    change(&app, |shelf| shelf.remove_group(id))
}

/// Undo of [`shelf_remove_group`]: puts the group removed last back at its place, if it is this one.
#[tauri::command(async)]
pub fn shelf_restore_group(app: AppHandle, id: u64) -> Result<Listing, String> {
    change(&app, |shelf| shelf.restore_group(id))
}

/// Opens every file of a group, each in its default app. An error when some did not open: the line the panel then
/// shows. The others are opened all the same.
#[tauri::command(async)]
pub fn shelf_open_group(app: AppHandle, id: u64) -> Result<(), String> {
    let files = with_shelf(&app, |shelf| shelf.paths_in(id))?
        .ok_or_else(|| "This group is no longer on the shelf.".to_owned())?;

    // The names of the files that are gone, and of those that are there but did not open.
    let (mut gone, mut failed) = (Vec::new(), Vec::new());
    for file in &files {
        match reveal::open(file) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => gone.push(name_of(file)),
            Err(_) => failed.push(name_of(file)),
        }
    }
    let lines = [("Could not find", gone), ("Could not open", failed)];
    let lines: Vec<String> = lines.iter().filter_map(|(what, names)| line(what, names)).collect();
    if lines.is_empty() { Ok(()) } else { Err(lines.join(" ")) }
}

/// The Office app in front, by its name, when one is: the button at the bottom of the shelf then offers to add
/// the files open in it. Nothing on Windows.
#[tauri::command(async)]
pub fn shelf_front_app() -> Option<&'static str> {
    office::in_front().map(App::name)
}

/// What [`shelf_add_open`] answers: the shelf as it is now, and at most one line to show at the bottom. `trouble`
/// is the orange one.
#[derive(Serialize)]
pub struct AddedOpen {
    shelf: Listing,
    note: Option<String>,
    trouble: Option<String>,
}

/// Puts every file open in an Office app on the shelf, with no group, at the end. `from` is the app's name, as
/// the button has it. A file that is on the shelf already stays where it is.
///
/// The app is asked here, at the click, and never before. An error when it gave no answer: the line the panel
/// then shows.
#[tauri::command(async)]
pub fn shelf_add_open(app: AppHandle, from: String) -> Result<AddedOpen, String> {
    let from = App::named(&from).ok_or_else(|| format!("Shelf cannot ask {from}."))?;
    let name = from.name();
    let answers = office::ask(from).map_err(|refused| match refused {
        Refused::NoPermission => format!("Shelf does not have permission to ask {name}."),
        Refused::Slow => format!("{name} did not answer."),
        Refused::Failed => format!("Could not ask {name}."),
    })?;

    // Each answer is a file that is there, one that is not, or a file never saved, which is left out.
    let cloud = cloud_folder(&app);
    let (mut found, mut gone) = (Vec::new(), Vec::new());
    for answer in &answers {
        match office::place(answer, &cloud) {
            Place::Found(file) => found.push(file),
            Place::Missing(name) => gone.push(name),
            Place::Unsaved => {}
        }
    }

    let nothing_open = found.is_empty();
    let (added, shelf) = with_shelf(&app, |shelf| {
        let before = shelf.count();
        shelf.add(found);
        (shelf.count() - before, shelf.listing())
    })?;
    let trouble = line("Could not find", &gone);
    let note = match (added, nothing_open) {
        _ if trouble.is_some() => None,
        (0, false) => Some("Already on the shelf.".to_owned()),
        (0, true) => Some(format!("Nothing to add from {name}.")),
        _ => None,
    };
    Ok(AddedOpen { shelf, note, trouble })
}

/// The folder the OneDrive folders of this Mac are in. A test build has a scratch folder stand in for it.
fn cloud_folder(app: &AppHandle) -> PathBuf {
    #[cfg(feature = "dev-control")]
    {
        let _ = app;
        office::stand_in::cloud()
    }
    #[cfg(not(feature = "dev-control"))]
    {
        // With no home folder there is nowhere to look: an empty path holds no folder.
        let home = app.path().home_dir().unwrap_or_default();
        home.join("Library").join("CloudStorage")
    }
}

/// One line about some files: "Could not find Formules.pdf.", or "Could not find Formules.pdf and 2 more." Nothing
/// for no file.
fn line(what: &str, names: &[String]) -> Option<String> {
    let first = names.first()?;
    Some(match names.len() - 1 {
        0 => format!("{what} {first}."),
        more => format!("{what} {first} and {more} more."),
    })
}

/// A file's name, for a line the panel shows. The whole path would not fit.
fn name_of(file: &Path) -> String {
    let name = file.file_name().unwrap_or(file.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Where the row with this id is. The page names a row by its id, never by a path of its own.
fn path_of(app: &AppHandle, id: u64) -> Result<PathBuf, String> {
    with_shelf(app, |shelf| shelf.path_of(id).map(ToOwned::to_owned))?
        .ok_or_else(|| "This file is no longer on the shelf.".to_owned())
}

/// Changes the shelf, and answers with the shelf as it is now: what every command that changes it gives the page.
fn change(app: &AppHandle, action: impl FnOnce(&mut Shelf)) -> Result<Listing, String> {
    with_shelf(app, |shelf| {
        action(shelf);
        shelf.listing()
    })
}

/// Does something with the shelf and gives the result, or an error when the module does not run and there is no
/// shelf. `action` is a closure: a piece of code handed over to be run here, once the shelf is at hand.
fn with_shelf<T>(app: &AppHandle, action: impl FnOnce(&mut Shelf) -> T) -> Result<T, String> {
    let Some(state) = app.try_state::<ShelfState>() else {
        return Err(format!("The {} module is off.", MODULE.name));
    };
    let mut shelf = state.lock().unwrap();
    Ok(action(&mut shelf))
}
