//! What the interface can ask Sift to do. A thin layer: the logic is in `listing.rs`, and in `setup.rs` for the
//! settings window.
//!
//! `command(async)` runs a command away from the main thread, which draws the tray and the panel. Looking in a
//! folder can take a while: the first time, macOS asks the person about Downloads and the look waits for the answer,
//! and a folder kept in the cloud can be slow.
//!
//! As for the shelf, these exist even when the module is off. They then answer with an error.

use std::{io, path::PathBuf, sync::Mutex, time::SystemTime};

use tauri::{AppHandle, Emitter, Manager, ipc::Response};

use super::{
    MODULE, SiftState,
    clues::Clues,
    filing,
    folders::Folder,
    guess,
    listing::{self, Filed, Listing, Refused, Sift},
    setup::{self, Card, Page, Where},
};
use crate::{
    log::ActionLog,
    modules::ai::{self, commands::why},
    notify, preview, reveal, settings_window,
};

/// The side of a file's picture in the view, in points.
const PICTURE: f64 = 34.0;

/// The files in the watched folder: new, older and hidden. Looks at the folders now.
///
/// Also makes sure the watched folder is being watched: one that was not there before is tried again at each look.
/// And the dot on the tray icon follows what was found: the page looks again after each click.
#[tauri::command(async)]
pub fn sift_list(app: AppHandle) -> Result<Listing, String> {
    super::watch(&app);
    let listing = super::list(&app).ok_or_else(off)?;
    // The page shows them: no notification.
    super::looked(&app, &listing, false);
    Ok(listing)
}

/// Takes the cards that are in view on the page, by the names of their files, in the page's order. A model is
/// asked about the ones worth asking about (`ask` in what `sift_list` answered), one at a time, and the page is
/// told to look again at each answer. A file whose card left the view before its turn is not asked about.
#[tauri::command(async)]
pub fn sift_in_view(app: AppHandle, names: Vec<String>) {
    super::in_view(&app, &names);
}

/// Files a waiting file into a folder: one of those `sift_list` offered, given back as it was. Answers with what
/// the file's filed line shows, and the id of the action for `sift_undo`. The error says whether a file of the same
/// name is in the way: asked again with `keep_both`, the file goes next to it, with a number in its name.
#[tauri::command(async)]
pub fn sift_file(app: AppHandle, name: String, folder: PathBuf, keep_both: bool) -> Result<Filed, Refused> {
    let Some(sift) = app.try_state::<SiftState>() else {
        return Err(off().into());
    };
    let log = app.state::<Mutex<ActionLog>>();
    let mut sift = sift.lock().unwrap();
    let mut log = log.lock().unwrap();
    sift.file(&mut log, &name, &folder, keep_both)
}

/// The files filed away from the panel since it last asked, as from a notification. The page gives each its filed
/// line, with Undo. They are handed over once.
#[tauri::command(async)]
pub fn sift_filed_unseen(app: AppHandle) -> Result<Vec<Filed>, String> {
    with_sift(&app, |sift| Ok(sift.take_unseen()))
}

/// Puts a filed file back where it was.
#[tauri::command(async)]
pub fn sift_undo(app: AppHandle, action: u64) -> Result<(), String> {
    with_sift(&app, |sift| {
        let log = app.state::<Mutex<ActionLog>>();
        sift.undo(&mut log.lock().unwrap(), action)
    })?;
    // If the move was made from a notification, the one that says "Moved" goes.
    super::forget_moved(&app, action);
    Ok(())
}

/// Skips a new file: "later". It stays where it is, and joins the older downloads.
#[tauri::command(async)]
pub fn sift_skip(app: AppHandle, name: String) -> Result<(), String> {
    with_sift(&app, |sift| sift.skip(&name, SystemTime::now()))
}

/// Takes a skip back: the file is new again.
#[tauri::command(async)]
pub fn sift_unskip(app: AppHandle, name: String) -> Result<(), String> {
    with_sift(&app, |sift| sift.unskip(&name, SystemTime::now()))
}

/// Hides a file: "not for a while". It stays where it is, and is listed apart until its time runs out.
#[tauri::command(async)]
pub fn sift_hide(app: AppHandle, name: String) -> Result<(), String> {
    with_sift(&app, |sift| sift.hide(&name, SystemTime::now()))
}

/// Hides every older download at once. Answers with the names of the files it hid, for `sift_unhide` to undo it.
#[tauri::command(async)]
pub fn sift_hide_older(app: AppHandle) -> Result<Vec<String>, String> {
    with_sift(&app, |sift| sift.hide_older(SystemTime::now()))
}

/// Shows hidden files again. They come back among the older downloads.
#[tauri::command(async)]
pub fn sift_unhide(app: AppHandle, names: Vec<String>) -> Result<(), String> {
    with_sift(&app, |sift| sift.unhide(&names, SystemTime::now()))
}

/// A file's picture as Finder shows it, as the bytes of a PNG. `scale` is the screen's pixels per point.
///
/// An error when there is none, as on Windows for now: the page then draws a plain icon.
#[tauri::command(async)]
pub fn sift_preview(app: AppHandle, name: String, scale: f64) -> Result<Response, String> {
    let file = with_sift(&app, |sift| sift.in_watched(&name))?;
    // Between a plain screen and the sharpest ones. Anything else is not a screen.
    let scale = if scale.is_finite() { scale.clamp(1.0, 3.0) } else { 2.0 };
    preview::png(&file, PICTURE, scale)
        .map(Response::new)
        .ok_or_else(|| "No picture for this file.".to_owned())
}

/// Shows a waiting file in Finder, or in Explorer on Windows.
#[tauri::command(async)]
pub fn sift_show(app: AppHandle, name: String) -> Result<(), String> {
    let file = with_sift(&app, |sift| sift.in_watched(&name))?;
    reveal::show(&file).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "This file is no longer there.".to_owned(),
        _ => format!("Shelf could not show it: {error}"),
    })
}

/// Shows a file that was filed, where it is now: in the folder it went to. `action` is the id `sift_file` answered.
#[tauri::command(async)]
pub fn sift_show_filed(app: AppHandle, action: u64) -> Result<(), String> {
    with_sift(&app, |_| Ok(()))?;
    let file = listing::filed(&app.state::<Mutex<ActionLog>>().lock().unwrap(), action)?;
    reveal::show(&file).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "The file is no longer where Sift put it.".to_owned(),
        _ => format!("Shelf could not show it: {error}"),
    })
}

/// Sift's page of the settings window, read now. Unlike the commands above, the ones for this page work with the
/// module off: the list of folders can be set before Sift is switched on.
///
/// Sift takes what the file says at the same time. So a change made by hand counts as soon as the page shows it.
#[tauri::command(async)]
pub fn sift_settings(app: AppHandle) -> Page {
    if super::reload(&app) {
        let _ = app.emit(settings_window::CHANGED, ());
    }
    page(&app)
}

/// Saves the list of folders as the page has it: its order, what each card is, its name and its keywords.
#[tauri::command(async)]
pub fn sift_set_folders(app: AppHandle, cards: Vec<Card>) -> Result<Page, String> {
    change(&app, |at| setup::set_cards(at, &cards))
}

/// Adds folders at the end of the list: the one the picker gave, or the ones dropped on the list.
#[tauri::command(async)]
pub fn sift_add_folders(app: AppHandle, folders: Vec<PathBuf>) -> Result<Page, String> {
    change(&app, |at| setup::add(at, &folders))
}

/// Sets the folder new files arrive in. Without one, it is the system's Downloads folder.
#[tauri::command(async)]
pub fn sift_set_watched(app: AppHandle, folder: Option<PathBuf>) -> Result<Page, String> {
    change(&app, |at| setup::set_watched(at, folder.as_deref()))
}

/// Sets how many days a hidden file stays hidden. 0 means for good.
#[tauri::command(async)]
pub fn sift_set_hide_days(app: AppHandle, days: u32) -> Result<Page, String> {
    change(&app, |at| setup::set_hide_days(at, days))
}

/// Sets whether a notification says so when a new file has a guess. Switched on, macOS asks the person once whether
/// Shelf may post.
#[tauri::command(async)]
pub fn sift_set_notify(app: AppHandle, on: bool) -> Result<Page, String> {
    let done = change(&app, |at| setup::set_notify(at, on));
    if on && done.is_ok() {
        notify::ask();
    }
    done
}

/// Sets whether Sift moves a new file by itself when its guess is sure. A notification then says where it went,
/// with Undo.
#[tauri::command(async)]
pub fn sift_set_auto_move(app: AppHandle, on: bool) -> Result<Page, String> {
    change(&app, |at| setup::set_auto_move(at, on))
}

/// Asks the model the settings name where a made-up file goes, among made-up folders, and answers with one line
/// for the AI page: what the model said, and how long it took. It is the page's "Try" button, and it works with
/// both modules off: it is there to check the server before anything relies on it.
#[tauri::command(async)]
pub fn sift_try_model(app: AppHandle) -> Result<String, String> {
    const FILE: &str = "devoir 4 - cinématique.docx";
    let model = ai::configured(&app)?;
    let folders: Vec<Folder> = ["Chimie", "English", "Histoire", "Physique"]
        .iter()
        .map(|name| Folder {
            name: (*name).to_owned(),
            path: PathBuf::from(name),
            keywords: Vec::new(),
        })
        .collect();
    let clues = Clues {
        name: FILE.to_owned(),
        size: 48_000,
        ..Clues::default()
    };

    let asked = std::time::Instant::now();
    let guessed = guess::ask(&model, &clues, &folders).map_err(|error| why(&error))?;
    let took = asked.elapsed().as_secs_f32();
    Ok(match guessed {
        Some(guessed) => format!(
            "\"{FILE}\": {}, {}. {took:.1} s.",
            guessed.path.display(),
            if guessed.sure { "sure" } else { "not sure" }
        ),
        None => format!("\"{FILE}\": no folder. {took:.1} s."),
    })
}

/// How often the model's guess was the folder a file went to, in one line for the AI page. Counted from the action
/// log each time, so it starts again when the log is cleared. It works with both modules off.
#[tauri::command(async)]
pub fn sift_model_tally(app: AppHandle) -> Result<String, String> {
    let log = app.state::<Mutex<ActionLog>>();
    let actions = (log.lock().unwrap().actions()).map_err(|error| format!("Shelf could not read its log: {error}"))?;
    Ok(filing::tally_line(&filing::tally(&actions)))
}

/// The page as it is now, with whether Shelf may post notifications.
fn page(app: &AppHandle) -> Page {
    let mut page = super::with_where(app, setup::read);
    page.may_notify = Some(notify::state());
    page
}

/// Changes Sift's settings, then has Sift take them at once, and answers with the page as it is now.
fn change(app: &AppHandle, change: impl FnOnce(&Where) -> Result<(), String>) -> Result<Page, String> {
    let done = super::with_where(app, change);
    // Also when it was refused: of several folders to add, some may have been added.
    super::reload(app);
    let _ = app.emit(settings_window::CHANGED, ());
    done.map(|()| page(app))
}

/// Does something with Sift and gives the result, or an error when the module does not run.
fn with_sift<T>(app: &AppHandle, action: impl FnOnce(&mut Sift) -> Result<T, String>) -> Result<T, String> {
    let Some(state) = app.try_state::<SiftState>() else {
        return Err(off());
    };
    let mut sift = state.lock().unwrap();
    action(&mut sift)
}

/// What a command answers when the module does not run.
fn off() -> String {
    format!("The {} module is off.", MODULE.name)
}
