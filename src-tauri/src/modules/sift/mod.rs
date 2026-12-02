//! The Sift module: files new downloads into the folders the person listed.
//!
//! - `config.rs` is Sift's own part of the settings file.
//! - `folders.rs` reads the folders to file into, from the list in the settings.
//! - `order.rs` decides which folders come first for a file: the ones named in the file's name, or by a keyword.
//! - `waiting.rs` lists the files that wait to be filed.
//! - `watch.rs` watches the watched folder, and says when something in it changed.
//! - `aside.rs` remembers the files the person put aside: skipped, or hidden for a while.
//! - `clues.rs` gathers what is known about a file, `inside.rs` reads the text in it, and `guess.rs` asks a model
//!   where it goes.
//! - `announce.rs` decides what a notification says about new files, and remembers the ones posted.
//! - `filing.rs` files one, through the action log, so that it can be undone, and counts from the log how often a
//!   model's guess was right.
//! - `listing.rs` puts those together: what the view shows, and what its buttons do.
//! - `setup.rs` is Sift's page of the settings window: what it shows, and what its controls change.
//! - `commands.rs` is what the interface may ask.
//!
//! All but the last are plain Rust. This file says what the module is, starts it, and joins it to the core.
//!
//! Sift guesses from a file's name first. When the name names no folder and the AI module runs, it asks a model:
//! about a file that just arrived, and about any other when its card comes into view. The files to ask about wait
//! in one line (`listing.rs`), and one worker, on a thread of its own, asks about them one after the other. The
//! answer shows when it comes, and counts for the folders the model picked from: after a change of the folders or
//! of their keywords, the file is asked about again. With no model Sift works as without the module: it offers
//! the folders, and the person picks one.
//!
//! Sift looks at the folders when the interface asks. While it runs it also watches the watched folder, and tells
//! the interface when to ask again. With the panel closed, a dot on the tray icon says that a new file waits, and
//! a notification offers to file one that has a guess. Set to move files by itself, Sift files it, and the
//! notification says where it went, with Undo.

use std::{io, path::Path, sync::Mutex, thread, time::SystemTime};

use tauri::{AppHandle, Emitter, Manager};

use self::{
    announce::{About, Guess, News, Told},
    aside::Aside,
    config::{Config, Places},
    filing::By,
    listing::{Key, Listing, Row, Sift},
    setup::Where,
    watch::Watch,
};
use super::{Module, System, ai};
use crate::{
    DataDir,
    log::ActionLog,
    notify::{self, Button, Click, Notice},
    panel,
    settings::{self, Settings},
    storage::{self, Stored},
    tray,
};

mod announce;
mod aside;
mod clues;
pub mod commands;
mod config;
mod filing;
mod folders;
mod guess;
mod inside;
mod listing;
mod order;
mod setup;
mod waiting;
mod watch;

pub const MODULE: Module = Module {
    id: "sift",
    name: "Sift",
    about: "Moves downloaded files into your folders in one click",
    systems: &[System::MacOs, System::Windows],
};

/// Sent to every window when something changed in the watched folder: a file arrived, left, or was renamed. The
/// Sift view then looks again.
const CHANGED: &str = "sift-changed";

/// Sift, shared by the commands. A `Mutex` lets only one of them use it at a time.
type SiftState = Mutex<Sift>;

/// The watch on the watched folder. `None` while that folder is not there.
type WatchState = Mutex<Option<Watch>>;

/// The new files Sift has seen, and the notifications it posted.
type ToldState = Mutex<Told>;

/// The buttons of Sift's notifications.
const MOVE: &str = "sift-move";
const UNDO: &str = "sift-undo";

/// Starts the module: reads its settings and the list of files put aside, starts watching the watched folder, and
/// looks in it once, for the dot on the tray icon.
///
/// `settings_problem` says why the settings file could not be read, when it could not. Sift then runs with nothing
/// set, and its view says what is wrong.
///
/// When the module does not run this is never called, and nothing of Sift exists.
pub fn start(app: &AppHandle, settings: &Settings, data: &Path, settings_problem: Option<&str>) {
    let now = SystemTime::now();
    let loaded = match settings_problem {
        Some(problem) => Err(format!("{} could not be read: {problem}.", settings::FILE)),
        None => config::load(settings, data, now),
    };
    let (places, problem) = places(app, loaded, now);
    let notifies = places.notify;
    app.manage(SiftState::new(Sift::new(places, problem, Aside::load(data))));
    app.manage(WatchState::default());
    app.manage(ToldState::default());
    let hears = app.clone();
    notify::listen(move |id, click| clicked(&hears, id, &click));
    if notifies {
        notify::ask();
    }
    // On a thread of its own: this is the main thread, which draws the tray, and a folder kept in the cloud can be
    // slow to answer.
    let app = app.clone();
    thread::spawn(move || {
        watch(&app);
        look(&app, false);
    });
}

/// Looks at the folders, for the dot on the tray icon and, with `announce`, for a notification about what just
/// arrived. It is called when Sift starts, at each change in the watched folder, and after each change of the
/// settings. Only a change in the watched folder is news. Call it away from the main thread. Does nothing when the
/// module does not run.
fn look(app: &AppHandle, announce: bool) {
    if let Some(listing) = list(app) {
        looked(app, &listing, announce);
    }
}

/// What is in the watched folder now, with the model to ask as the settings name it now. `None` when the module
/// does not run.
fn list(app: &AppHandle) -> Option<Listing> {
    let sift = app.try_state::<SiftState>()?;
    let model = ai::for_sift(app);
    let mut sift = sift.lock().unwrap();
    sift.asks(model);
    Some(sift.list(SystemTime::now()))
}

/// What follows every look, Sift's own or one the interface asked for: the dot on the tray icon, the notifications
/// that no longer mean anything taken away, and, with `announce`, the files that just arrived: a model is asked
/// about the ones whose name gives no guess, and a notification says so if one of them has a guess.
fn looked(app: &AppHandle, listing: &Listing, announce: bool) {
    tray::mark(app, listing.has_new());
    let Listing::Ready { fresh, .. } = listing else {
        return;
    };
    let (Some(sift), Some(told)) = (app.try_state::<SiftState>(), app.try_state::<ToldState>()) else {
        return;
    };
    let arrived = {
        let mut told = told.lock().unwrap();
        // Seen from now on, whether or not they are announced.
        let arrived = told.unseen(fresh);
        notify::remove(&told.outdated(fresh));
        arrived
    };
    // Only what just arrived is news, and only after a change in the watched folder.
    if !announce || arrived.is_empty() {
        return;
    }
    // Asked about at once, with the panel closed too: the notification needs the answer.
    let joined = sift.lock().unwrap().arrived(&arrived, SystemTime::now());
    if joined {
        ask(app);
    }
    tell(app, &arrived);
}

/// Takes the cards that are in view on the page, by the names of their files. A model is asked about the ones
/// worth asking about, before any other file. Does nothing when the module does not run.
pub(super) fn in_view(app: &AppHandle, names: &[String]) {
    let Some(sift) = app.try_state::<SiftState>() else {
        return;
    };
    let model = ai::for_sift(app);
    let joined = {
        let mut sift = sift.lock().unwrap();
        sift.asks(model);
        sift.in_view(names, SystemTime::now())
    };
    if joined {
        ask(app);
    }
}

/// Files joined the line of those to ask a model about: every window is told to look again, so that their cards
/// say so, and the worker is started unless it is at work already.
fn ask(app: &AppHandle) {
    let _ = app.emit(CHANGED, ());
    let Some(sift) = app.try_state::<SiftState>() else {
        return;
    };
    if sift.lock().unwrap().needs_worker() {
        let app = app.clone();
        thread::spawn(move || work(&app));
    }
}

/// The worker: asks a model about the files of the line, one after the other, until none is left. There is only
/// ever one, so the server gets one question at a time. An answer takes about a second, and the first one much
/// longer when the server has to load the model. Every window is told to look again after each answer. What the
/// model is sure of is announced for the files that just arrived, together once the last of them has its answer.
///
/// With no server running, the first question is refused at once, the files that wait are not asked about, and
/// nothing shows.
fn work(app: &AppHandle) {
    let sift = app.state::<SiftState>();
    // The files that just arrived and have their answer, not announced yet.
    let mut news: Vec<Key> = Vec::new();
    loop {
        // The settings are read before each question: the module may have been switched off meanwhile.
        let model = ai::for_sift(app);
        let next = {
            let mut sift = sift.lock().unwrap();
            sift.asks(model);
            sift.next_to_ask()
        };
        let Some(file) = next else {
            break;
        };
        let clues = clues::gather(&file.path, &file.name, file.size);
        let answer = guess::ask(&file.model, &clues, &file.folders)
            .map_err(|error| eprintln!("the model gave no answer about {}: {error}", file.name));
        let more_news = {
            let mut sift = sift.lock().unwrap();
            sift.answered(file.key.clone(), answer, &file.folders, &file.model, SystemTime::now());
            sift.news_waits()
        };
        let _ = app.emit(CHANGED, ());
        if file.news {
            news.push(file.key);
        }
        if !more_news {
            tell_answers(app, &std::mem::take(&mut news));
        }
    }
    tell_answers(app, &news);
}

/// Says what a model answered about these files, which just arrived: see `tell`.
fn tell_answers(app: &AppHandle, news: &[Key]) {
    if news.is_empty() {
        return;
    }
    if let Some(Listing::Ready { fresh, .. }) = &list(app) {
        let rows: Vec<&Row> = fresh.iter().filter(|row| news.contains(&row.key())).collect();
        tell(app, &rows);
    }
}

/// Says what there is to say about these files, which just arrived: a notification, if one of them has a guess.
/// Set to move files by itself, Sift files the ones with a guess instead, and the notification says where they
/// went.
///
/// Nothing is said while the panel is open: it shows the files itself. Nothing is moved then either.
fn tell(app: &AppHandle, rows: &[&Row]) {
    if rows.is_empty() {
        return;
    }
    let (Some(sift), Some(told)) = (app.try_state::<SiftState>(), app.try_state::<ToldState>()) else {
        return;
    };
    let (notifies, by_itself, watched) = {
        let sift = sift.lock().unwrap();
        (sift.notifies(), sift.moves_by_itself(), setup::last(sift.watched()))
    };
    if !notifies || panel::is_open(app) {
        return;
    }
    // A move nobody is told about would be a file that vanished: Sift only moves by itself when the notification
    // can be posted. A build that cannot post at all says on standard output what it would post, for the tests.
    if by_itself && matches!(notify::state(), notify::State::Allowed | notify::State::Unavailable) {
        move_by_itself(app, rows.iter().filter_map(|row| announce::guess(row)).collect());
        return;
    }
    let Some(news) = announce::news(rows) else {
        return;
    };
    let (title, body) = announce::words(&news, &watched);
    match news {
        News::One(guess) => {
            let notice = Notice {
                id: format!("sift-file:{}", guess.file),
                title,
                body,
                button: Some(Button {
                    action: MOVE,
                    title: format!("Move to {}", guess.folder),
                }),
            };
            notify::post(&notice);
            told.lock().unwrap().posted(notice.id, About::File(guess));
        }
        // No button: a click opens the panel on Sift.
        News::Several(_) => notify::post(&Notice {
            id: "sift-files".to_owned(),
            title,
            body,
            button: None,
        }),
    }
}

/// Files each of these files into the folder guessed for it, and says so in a notification: with Undo for one
/// file, as a summary for several. The panel gives each its filed line, with Undo, the next time it opens. A file
/// that cannot be moved stays where it is, and a notification says why.
fn move_by_itself(app: &AppHandle, guesses: Vec<Guess>) {
    let (Some(sift), Some(told)) = (app.try_state::<SiftState>(), app.try_state::<ToldState>()) else {
        return;
    };
    let log = app.state::<Mutex<ActionLog>>();
    let mut moved = Vec::new();
    let mut actions = Vec::new();
    for guess in guesses {
        let filed = (sift.lock().unwrap()).file_unseen(&mut log.lock().unwrap(), &guess.file, &guess.path, By::Sift);
        match filed {
            Ok(action) => {
                moved.push(guess);
                actions.push(action);
            }
            // The same plain line the panel would show on the file's card.
            Err(why) => notify::post(&Notice {
                id: format!("sift-file:{}", guess.file),
                title: guess.file,
                body: why,
                button: None,
            }),
        }
    }
    if moved.is_empty() {
        return;
    }
    let (title, body) = announce::moved_words(&moved);
    if let ([guess], [action]) = (moved.as_slice(), actions.as_slice()) {
        let notice = Notice {
            id: moved_id(*action),
            title,
            body,
            button: Some(Button {
                action: UNDO,
                title: "Undo".to_owned(),
            }),
        };
        notify::post(&notice);
        (told.lock().unwrap()).posted(
            notice.id,
            About::Moved {
                action: *action,
                file: guess.file.clone(),
            },
        );
    } else {
        // No button: a click opens the panel on Sift, where each file has its line with Undo.
        notify::post(&Notice {
            id: "sift-moved-files".to_owned(),
            title,
            body,
            button: None,
        });
    }
    // An open panel looks again, and the dot follows.
    let _ = app.emit(CHANGED, ());
    look(app, false);
}

/// A click on one of Sift's notifications. Its button files the file, or puts it back. A click on the notification
/// itself, or on one Sift no longer remembers, opens the panel on Sift.
fn clicked(app: &AppHandle, id: &str, click: &Click) {
    let (Some(sift), Some(told)) = (app.try_state::<SiftState>(), app.try_state::<ToldState>()) else {
        return;
    };
    let about = match click {
        Click::Button(_) => told.lock().unwrap().take(id),
        Click::Notice => None,
    };
    let log = app.state::<Mutex<ActionLog>>();
    let done = match (click, about) {
        (Click::Button(button), Some(About::File(guess))) if button == MOVE => {
            // The panel did not make this move: it gets the file's filed line when it next looks.
            let filed =
                (sift.lock().unwrap()).file_unseen(&mut log.lock().unwrap(), &guess.file, &guess.path, By::Person);
            filed
                .map(|action| {
                    let notice = Notice {
                        id: moved_id(action),
                        title: format!("Moved to {}", guess.folder),
                        body: guess.file.clone(),
                        button: Some(Button {
                            action: UNDO,
                            title: "Undo".to_owned(),
                        }),
                    };
                    notify::remove(&[id.to_owned()]);
                    notify::post(&notice);
                    (told.lock().unwrap()).posted(
                        notice.id,
                        About::Moved {
                            action,
                            file: guess.file.clone(),
                        },
                    );
                })
                .map_err(|why| (guess.file, why))
        }
        (Click::Button(button), Some(About::Moved { action, file })) if button == UNDO => {
            let undone = sift.lock().unwrap().undo(&mut log.lock().unwrap(), action);
            undone
                .map(|()| notify::remove(&[id.to_owned()]))
                .map_err(|why| (file, why))
        }
        _ => {
            // On the main thread, as everything about the panel.
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || panel::show_on(&handle, MODULE.id));
            return;
        }
    };
    match done {
        // An open panel looks again, and the dot follows. Undo brings the file back with the moment it had, so it
        // is not news.
        Ok(()) => {
            let _ = app.emit(CHANGED, ());
            look(app, false);
        }
        // The same plain line the panel would show on the file's card. A click on it opens the panel.
        Err((file, why)) => notify::post(&Notice {
            id: id.to_owned(),
            title: file,
            body: why,
            button: None,
        }),
    }
}

/// The name of the notification that says a file was moved.
fn moved_id(action: u64) -> String {
    format!("sift-moved:{action}")
}

/// Takes away the notification that says a file was moved, once the panel has undone that move: its Undo button
/// has nothing left to do.
pub(super) fn forget_moved(app: &AppHandle, action: u64) {
    let id = moved_id(action);
    if let Some(told) = app.try_state::<ToldState>() {
        told.lock().unwrap().take(&id);
    }
    notify::remove(&[id]);
}

/// Puts the watch on the folder Sift watches now. It is called when Sift starts, after each change of the settings,
/// and before each look, so a watched folder that was not there is tried again then. Does nothing when the watch is
/// in place already, or when the module does not run.
///
/// With the panel closed no window hears of a change: only the dot on the tray icon follows.
fn watch(app: &AppHandle) {
    let (Some(sift), Some(state)) = (app.try_state::<SiftState>(), app.try_state::<WatchState>()) else {
        return;
    };
    // Held to the end, so that of two calls at once the later one decides.
    let mut watch = state.lock().unwrap();
    let folder = sift.lock().unwrap().watched().to_path_buf();
    if !folder.is_dir() {
        // The view says that the folder is not there.
        *watch = None;
        return;
    }
    if watch.as_ref().is_some_and(|watch| watch.folder() == folder) {
        return;
    }
    // The old watch ends first.
    *watch = None;
    let hears = app.clone();
    let started = Watch::start(&folder, move || {
        let _ = hears.emit(CHANGED, ());
        look(&hears, true);
    });
    match started {
        Ok(started) => *watch = Some(started),
        // Sift still works: it looks when the interface asks, as it did before it watched.
        Err(error) => eprintln!("could not watch {}: {error}", folder.display()),
    }
}

/// The folder being watched, for the test aid. `None` when nothing is.
#[cfg(feature = "dev-control")]
pub fn watching(app: &AppHandle) -> Option<std::path::PathBuf> {
    let state = app.try_state::<WatchState>()?;
    let watch = state.lock().unwrap();
    watch.as_ref().map(|watch| watch.folder().to_path_buf())
}

/// Reads Sift's part of the settings file again, so that a change counts at once, with no restart. It is called
/// after each change made in the settings window, and each time that window shows Sift's page: what the page shows
/// is what Sift goes by. The watch moves with the watched folder. Says whether anything is different. Does nothing
/// when the module does not run.
pub fn reload(app: &AppHandle) -> bool {
    let Some(state) = app.try_state::<SiftState>() else {
        return false;
    };
    let data = &app.state::<DataDir>().0;
    let now = SystemTime::now();
    let loaded = config::settings_in(data).and_then(|settings| config::load(&settings, data, now));
    let (places, problem) = places(app, loaded, now);
    let changed = state.lock().unwrap().set(places, problem);
    watch(app);
    look(app, false);
    changed
}

/// The settings ready to use, and what is wrong with them when they could not be read. Sift then has nothing set.
fn places(app: &AppHandle, loaded: Result<(Config, SystemTime), String>, now: SystemTime) -> (Places, Option<String>) {
    let (config, since, problem) = match loaded {
        Ok((config, since)) => (config, since, None),
        Err(problem) => (Config::default(), now, Some(problem)),
    };
    (
        with_where(app, |at| config.places(since, at.home, at.downloads)),
        problem,
    )
}

/// Does something that needs to know where things are on this machine.
fn with_where<T>(app: &AppHandle, action: impl FnOnce(&Where) -> T) -> T {
    let paths = app.path();
    let home = paths.home_dir().ok();
    // An empty path if the system names no Downloads folder: the view then says that the folder is not there.
    let downloads = paths.download_dir().unwrap_or_default();
    action(&Where {
        data: &app.state::<DataDir>().0,
        home: home.as_deref(),
        downloads: &downloads,
    })
}

/// Whether something in Sift's settings needs the person: a folder on the list that is not there, or settings that
/// cannot be read. Never when the module does not run. Looks at the folders, so call it away from the main thread.
pub fn needs_a_look(app: &AppHandle) -> bool {
    is_running(app) && with_where(app, |at| setup::read(at).needs_a_look())
}

/// The name of Sift's own file in the app's data folder: the list of files put aside.
pub const STORED_FILE: &str = aside::FILE;

/// Sift's own file in the app's data folder, for the settings window's Storage page.
pub fn stored(data: &Path) -> Stored {
    let (skipped, hidden) = Aside::load(data).counts();
    let all = skipped + hidden;
    let size = Stored::size_of(data, aside::FILE);
    Stored {
        file: aside::FILE,
        title: "Files put aside",
        about: "The downloads you skipped or hid.",
        size,
        large: storage::is_large(size),
        detail: format!("{skipped} skipped, {hidden} hidden"),
        warning: Some(if all == 1 {
            "The file in this list will show again in Sift.".to_owned()
        } else {
            format!("The {all} files in this list will show again in Sift.")
        }),
        verb: "Clear",
    }
}

/// Clears that file: every file put aside shows again.
pub fn clear_stored(app: &AppHandle) -> io::Result<()> {
    let cleared = match app.try_state::<SiftState>() {
        Some(state) => state.lock().unwrap().clear_aside(),
        // The module does not run: only the file is there to clear.
        None => Aside::load(&app.state::<DataDir>().0).clear(),
    };
    // A skipped file is new again. It is not news.
    look(app, false);
    cleared
}

/// Whether the module was started.
pub fn is_running(app: &AppHandle) -> bool {
    app.try_state::<SiftState>().is_some()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::{log::ActionLog, scratch::Scratch};

    /// The whole route, piece by piece: what waits, which folders to offer, file it, take it back.
    #[test]
    fn a_download_is_offered_its_folders_then_filed_then_put_back() {
        let scratch = Scratch::new("sift-route");
        let downloads = scratch.dir().join("Downloads");
        let term = scratch.dir().join("Documents/Autumn");
        for course in ["Chimie", "English", "Physique"] {
            fs::create_dir_all(term.join(course)).unwrap();
        }
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join("Physique - labo 3.pdf"), "the lab").unwrap();
        fs::write(downloads.join("lecture.pdf.crdownload"), "half of it").unwrap();
        let mut log = ActionLog::new(&scratch.dir().join("data"));

        // One file waits: the other is still downloading.
        let waiting = waiting::waiting(&downloads).unwrap();
        assert_eq!(waiting.len(), 1);
        let file = &waiting[0];
        assert_eq!(file.name, "Physique - labo 3.pdf");

        // The folders the list gives, with the one named in the file's name first.
        let list = [config::Source {
            path: term,
            inside: true,
            name: String::new(),
            keywords: Vec::new(),
        }];
        let choices = order::choices(&folders::offered(&list).folders, &file.name);
        let offered: Vec<&str> = choices.iter().map(|choice| choice.name.as_str()).collect();
        assert_eq!(offered, ["Physique", "Chimie", "English"]);
        assert!(choices[0].named);

        // The person clicks the first one.
        let folder = choices[0].path.clone();
        let action = filing::file_into(&mut log, &file.path, &folder, false, "You chose Physique").unwrap();
        assert_eq!(action.module, "sift");
        assert_eq!(
            fs::read_to_string(folder.join("Physique - labo 3.pdf")).unwrap(),
            "the lab"
        );
        assert!(waiting::waiting(&downloads).unwrap().is_empty());

        // And changes their mind.
        log.undo(action.id).unwrap();
        assert_eq!(waiting::waiting(&downloads).unwrap().len(), 1);
        assert!(!folder.join("Physique - labo 3.pdf").exists());
    }
}
