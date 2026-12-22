//! What the Sift view shows, and what its buttons do. Plain Rust: the commands in `commands.rs` only pass things on.
//!
//! Each look reads the watched folder and the folders to file into again, so the view is never behind what is on
//! disk. When to look is not decided here: the page asks, and `watch.rs` tells it of a change in the watched folder.
//! Kept between two looks: the list of files put aside, and what a model said about each file.
//!
//! A model is asked about a file whose name gives no guess, one file at a time. The files to ask about wait in a
//! line: the ones whose card is in view, then the ones that just arrived. `mod.rs` has the one worker that goes
//! through it. An answer only counts for the folders the model picked from: when a folder or a keyword changes, the
//! file is asked about again.
//!
//! A file in the watched folder is in one of three lists:
//!
//! - **new**: it arrived since Sift was switched on, and was not put aside;
//! - **older**: it was there before, or it was skipped ("later");
//! - **hidden**: it was hidden ("not for a while"), and comes back among the older ones when its time runs out.

use std::{
    collections::{HashMap, VecDeque},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use super::{
    announce,
    aside::Aside,
    config::Places,
    filing::{self, By},
    folders::{self, Folder},
    guess::Guessed,
    order::{self, Choice},
    waiting::{self, Waiting},
};
use crate::{
    log::{self, ActionLog},
    modules::ai::Model,
    names::own_name,
};

/// How long Sift waits before it asks again about a file the model gave no answer for.
const ASK_AGAIN: Duration = Duration::from_secs(60);

/// Sift while it runs: where it looks, where it files, and what was put aside.
pub struct Sift {
    places: Places,
    /// What is wrong with the settings, when they could not be read. Nothing is listed until that is fixed.
    settings_problem: Option<String>,
    aside: Aside,
    /// When each file Sift filed had arrived, by the id of the move in the action log. Undo gives the file that
    /// moment back. Kept until Shelf quits: an Undo only exists while the panel that filed the file is open.
    filed: HashMap<u64, SystemTime>,
    /// The moves made away from the panel, as from a notification, that the panel has not shown yet.
    unseen: Vec<Filed>,
    /// The model to ask, as the settings named it at the last look. `None` when there is none to ask: the AI module
    /// is off, or its switch for Sift is.
    model: Option<Model>,
    /// What a model was asked about a file, by file. Kept until Shelf quits: a file is asked about once for the
    /// same folders.
    asked: HashMap<Key, Asked>,
    /// The files that wait for their turn to be asked about, the next one first: the ones whose card is in view,
    /// then the ones that just arrived.
    line: VecDeque<Wanted>,
    /// Whether a worker is going through the line. There is only ever one.
    working: bool,
}

/// A file that waits for its turn to be asked about.
#[derive(Debug)]
struct Wanted {
    key: Key,
    /// Whether it just arrived: what the model is sure of is then announced. Such a file keeps its place in the
    /// line when its card is not in view. Any other leaves the line with its card.
    news: bool,
}

/// A file as Sift tells files apart: by its name and the moment it arrived, in milliseconds since 1970. A later
/// download of the same name is another file.
pub type Key = (String, u64);

/// Where a question to a model about a file stands.
#[derive(Debug, PartialEq)]
enum Asked {
    /// The answer is on its way.
    Asking,
    /// The model answered: a folder, or none. With the mark of the folders it picked from (`mark_of`): the answer
    /// counts while Sift offers those same folders.
    Answered(Option<Guessed>, u64),
    /// No answer came from this model at this moment. Sift asks again later, or at once when the settings name
    /// another model.
    Failed(Model, SystemTime),
}

/// The file to ask a model about next, with the model and the folders it can pick from.
#[derive(Debug)]
pub struct ToAsk {
    pub key: Key,
    pub path: PathBuf,
    pub name: String,
    /// In bytes.
    pub size: u64,
    /// Whether the file just arrived: what the model is sure of is then announced.
    pub news: bool,
    pub model: Model,
    pub folders: Vec<Folder>,
}

/// What the view shows. `tag` writes which of the two it is in the JSON, as `"state": "ready"` or
/// `"state": "stuck"`, for the page to tell them apart.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Listing {
    Ready {
        /// The files that arrived since Sift was switched on, newest first.
        fresh: Vec<Row>,
        /// The files that were there before, and the skipped ones, newest first.
        older: Vec<Row>,
        /// The hidden files, newest first.
        hidden: Vec<Hidden>,
    },
    Stuck(Stuck),
}

impl Listing {
    /// Whether a new file waits: the tray icon then has its dot.
    pub fn has_new(&self) -> bool {
        matches!(self, Self::Ready { fresh, .. } if !fresh.is_empty())
    }
}

/// One file that waits, with the folders offered for it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    pub path: PathBuf,
    pub name: String,
    /// In bytes.
    pub size: u64,
    /// When it arrived, in milliseconds since 1970. The page uses it to keep a filed row at its place.
    pub arrived: u64,
    /// Every folder to file into, the ones named in the file's name first. When a model guessed one, that one is
    /// the very first.
    pub choices: Vec<Choice>,
    /// Whether a model is being asked where the file goes, or the file waits for its turn.
    pub asking: bool,
    /// Whether the file is worth asking a model about: there is a model, the file's name gives no guess, and it was
    /// not asked about yet for the folders offered now. The page says so when the file's card comes into view.
    pub ask: bool,
}

impl Row {
    pub fn key(&self) -> Key {
        (self.name.clone(), self.arrived)
    }
}

/// A file that was filed, as the view shows it on its line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Filed {
    /// The id of the move in the action log, which is what Undo needs.
    pub action: u64,
    pub name: String,
    /// The name it has in the folder, when a number was added to keep it next to a file of the same name.
    pub renamed: Option<String>,
    /// The folder it went to.
    pub folder: Choice,
    /// When it had arrived, in milliseconds since 1970.
    pub arrived: u64,
}

/// Why a file was not filed.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refused {
    /// One plain line for the file's card.
    pub message: String,
    /// Whether a file of the same name is in the way. The card then offers to keep both.
    pub in_the_way: bool,
}

/// Any other reason is only its line. `From` is what lets `?` turn a plain line into a `Refused`.
impl From<String> for Refused {
    fn from(message: String) -> Self {
        Self {
            message,
            in_the_way: false,
        }
    }
}

/// A hidden file. It is one line in the view, with no folders to offer.
#[derive(Debug, PartialEq, Serialize)]
pub struct Hidden {
    pub name: String,
    /// When it arrived, in milliseconds since 1970.
    pub arrived: u64,
}

/// Why nothing can be listed.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stuck {
    /// What is wrong, in one line.
    pub message: String,
    /// What to do about it. May be empty.
    pub hint: String,
    /// Whether the settings window is the place to fix it, or to read more about it.
    pub in_settings: bool,
}

impl Stuck {
    fn in_settings(message: impl Into<String>, hint: &str) -> Self {
        Self {
            message: message.into(),
            hint: hint.to_owned(),
            in_settings: true,
        }
    }

    fn elsewhere(message: impl Into<String>, hint: &str) -> Self {
        Self {
            message: message.into(),
            hint: hint.to_owned(),
            in_settings: false,
        }
    }
}

const CHECK_FOLDERS: &str = "Check Sift's folders in Settings.";

impl Sift {
    pub fn new(places: Places, settings_problem: Option<String>, aside: Aside) -> Self {
        Self {
            places,
            settings_problem,
            aside,
            filed: HashMap::new(),
            unseen: Vec::new(),
            model: None,
            asked: HashMap::new(),
            line: VecDeque::new(),
            working: false,
        }
    }

    /// Takes the settings as they are now, in place of the ones Sift had: a change made in the settings window
    /// counts from the next look, with no restart. The list of files put aside stays. Says whether anything is
    /// different.
    pub fn set(&mut self, places: Places, settings_problem: Option<String>) -> bool {
        let changed = self.places != places || self.settings_problem != settings_problem;
        self.places = places;
        self.settings_problem = settings_problem;
        changed
    }

    /// The folder new files arrive in.
    pub fn watched(&self) -> &Path {
        &self.places.watched
    }

    /// Whether a notification says so when a new file has a guess.
    pub fn notifies(&self) -> bool {
        self.places.notify
    }

    /// Whether a new file with a sure guess is moved without a click.
    pub fn moves_by_itself(&self) -> bool {
        self.places.auto_move
    }

    /// Takes the model to ask from now on, as the settings name it now, or none. Call it before each look, and
    /// before each question: a change in the settings window then counts at once.
    pub fn asks(&mut self, model: Option<Model>) {
        self.model = model;
    }

    /// Takes the cards that are in view now, by the names of their files, in the page's order. The ones worth
    /// asking about join the line, at its front. A file whose card left the view before its turn leaves the line:
    /// it is asked about when the card comes back. Says whether a file joined.
    ///
    /// The page names files, and the core decides: a name that is not a file of the watched folder, or one that is
    /// not worth asking about, is passed over.
    pub fn in_view(&mut self, names: &[String], now: SystemTime) -> bool {
        // With no folder to offer there is nothing to ask.
        let Ok(folders) = self.folders() else {
            self.line.clear();
            return false;
        };
        let mark = mark_of(&folders);
        let mut waiting = std::mem::take(&mut self.line);
        let mut joined = false;
        for name in names {
            let Ok(path) = self.in_watched(name) else {
                continue;
            };
            let key = (name.clone(), milliseconds(waiting::arrived_at(&path)));
            if self.line.iter().any(|wanted| wanted.key == key) {
                continue;
            }
            if let Some(place) = waiting.iter().position(|wanted| wanted.key == key) {
                self.line.extend(waiting.remove(place));
            } else if self.worth_asking(&key, &order::choices(&folders, name), mark, now) {
                self.line.push_back(Wanted { key, news: false });
                joined = true;
            }
        }
        // Behind them, the files that just arrived and are not in view.
        self.line.extend(waiting.into_iter().filter(|wanted| wanted.news));
        joined
    }

    /// Takes the files that just arrived. The ones worth asking about join the line, behind the cards in view,
    /// whether or not the panel shows them: a notification may need the answer. Says whether a file joined.
    pub fn arrived(&mut self, rows: &[&Row], now: SystemTime) -> bool {
        let Ok(folders) = self.folders() else {
            return false;
        };
        let mark = mark_of(&folders);
        let mut joined = false;
        for row in rows {
            let key = row.key();
            if let Some(wanted) = self.line.iter_mut().find(|wanted| wanted.key == key) {
                wanted.news = true;
            } else if self.worth_asking(&key, &row.choices, mark, now) {
                self.line.push_back(Wanted { key, news: true });
                joined = true;
            }
        }
        joined
    }

    /// Whether a worker has to be started: files wait, and no worker is going through the line. It counts as
    /// started from now on, until `next_to_ask` has nothing more to give.
    pub fn needs_worker(&mut self) -> bool {
        let needed = !self.working && !self.line.is_empty();
        self.working |= needed;
        needed
    }

    /// The next file to ask about: the first of the line that is still there. It counts as being asked about from
    /// now on, and `answered` must follow. `None` when the line is empty, or when there is no model or no folder
    /// any more: the worker then ends.
    pub fn next_to_ask(&mut self) -> Option<ToAsk> {
        let next = self.first_in_line();
        if next.is_none() {
            self.line.clear();
            self.working = false;
        }
        next
    }

    fn first_in_line(&mut self) -> Option<ToAsk> {
        let model = self.model.clone()?;
        let folders = self.folders().ok()?;
        while let Some(Wanted { key, news }) = self.line.pop_front() {
            let Ok(path) = self.in_watched(&key.0) else {
                continue;
            };
            // Moved, or replaced by a later download of the same name, while it waited: nothing to ask.
            let Ok(metadata) = fs::metadata(&path) else {
                continue;
            };
            if milliseconds(waiting::arrived_at(&path)) != key.1 {
                continue;
            }
            self.asked.insert(key.clone(), Asked::Asking);
            return Some(ToAsk {
                name: key.0.clone(),
                key,
                path,
                size: metadata.len(),
                news,
                model,
                folders,
            });
        }
        None
    }

    /// Keeps what `model` answered about a file: a folder, none, or, with `Err`, no answer at all. `folders` are
    /// the ones it picked from, as `next_to_ask` gave them. After no answer the files that wait are not asked about
    /// either: each would wait as long. They leave the line, and count as not answered too.
    pub fn answered(
        &mut self,
        key: Key,
        answer: Result<Option<Guessed>, ()>,
        folders: &[Folder],
        model: &Model,
        now: SystemTime,
    ) {
        let asked = match answer {
            Ok(guessed) => Asked::Answered(guessed, mark_of(folders)),
            Err(()) => {
                for wanted in self.line.drain(..) {
                    self.asked.insert(wanted.key, Asked::Failed(model.clone(), now));
                }
                Asked::Failed(model.clone(), now)
            }
        };
        self.asked.insert(key, asked);
    }

    /// Whether a file that just arrived still waits for its turn.
    pub fn news_waits(&self) -> bool {
        self.line.iter().any(|wanted| wanted.news)
    }

    /// Whether a file is worth asking a model about: there is a model, the file's name gives no guess, and the file
    /// was not asked about yet, nor waits for its turn. `mark` is the mark of the folders offered now: an answer
    /// given for other folders does not count, so the file is asked about again. One the model gave no answer for
    /// is asked about again after a while, or at once with another model.
    fn worth_asking(&self, key: &Key, choices: &[Choice], mark: u64, now: SystemTime) -> bool {
        let Some(model) = &self.model else {
            return false;
        };
        let asked_already = match self.asked.get(key) {
            None => false,
            Some(Asked::Asking) => true,
            Some(Asked::Answered(_, for_folders)) => *for_folders == mark,
            Some(Asked::Failed(with, at)) => {
                with == model && !now.duration_since(*at).is_ok_and(|since| since >= ASK_AGAIN)
            }
        };
        !asked_already && !self.waits(key) && announce::named(choices).is_none()
    }

    /// Whether a file waits for its turn to be asked about.
    fn waits(&self, key: &Key) -> bool {
        self.line.iter().any(|wanted| wanted.key == *key)
    }

    /// The folder a model guessed for a file, when its answer was given for the folders with this mark. An answer
    /// given for other folders is not shown and not written in the log: the model has not seen the folders as they
    /// are now.
    fn guessed(&self, key: &Key, mark: u64) -> Option<&Guessed> {
        match self.asked.get(key) {
            Some(Asked::Answered(Some(guessed), for_folders)) if *for_folders == mark => Some(guessed),
            _ => None,
        }
    }

    /// Forgets every file put aside: they all show again. The settings window's Clear button.
    pub fn clear_aside(&mut self) -> io::Result<()> {
        self.aside.clear()
    }

    /// Looks at the watched folder and at the folders to file into. `now` is the moment of the look: a hidden file
    /// whose time has run out by then is shown again.
    pub fn list(&mut self, now: SystemTime) -> Listing {
        let folders = match self.folders() {
            Ok(folders) => folders,
            Err(stuck) => return Listing::Stuck(stuck),
        };
        let files = match self.look(now) {
            Ok(files) => files,
            Err(stuck) => return Listing::Stuck(stuck),
        };

        let mark = mark_of(&folders);
        let (mut fresh, mut older, mut hidden) = (Vec::new(), Vec::new(), Vec::new());
        for file in files {
            if self.aside.is_hidden(&file) {
                hidden.push(Hidden {
                    arrived: milliseconds(file.arrived),
                    name: file.name,
                });
            } else if self.is_older(&file) {
                older.push(self.row(file, &folders, mark, now));
            } else {
                fresh.push(self.row(file, &folders, mark, now));
            }
        }
        Listing::Ready { fresh, older, hidden }
    }

    /// Files the waiting file called `name` into `folder`, and gives what its filed line shows. With `keep_both`, a
    /// file of the same name in the folder is not in the way: this one gets a number in its name.
    ///
    /// The page names the file by its name, never by a path: it is in the watched folder. The folder must be one of
    /// those the list gives now, whatever the page says.
    pub fn file(&mut self, log: &mut ActionLog, name: &str, folder: &Path, keep_both: bool) -> Result<Filed, Refused> {
        self.file_by(log, name, folder, keep_both, By::Person)
    }

    /// Files a file as `file` does. `by` says who decided, for the reason written in the log.
    fn file_by(
        &mut self,
        log: &mut ActionLog,
        name: &str,
        folder: &Path,
        keep_both: bool,
        by: By,
    ) -> Result<Filed, Refused> {
        let file = self.in_watched(name)?;
        let folders = self.folders().map_err(|stuck| stuck.message)?;
        let offered = order::choices(&folders, name);
        let Some(choice) = offered.into_iter().find(|offered| offered.path == folder) else {
            return Err(format!("{} is not in the list of folders.", own_name(folder)).into());
        };

        let arrived = waiting::arrived_at(&file);
        // What a model said about this file goes in the log with the move, whichever folder was chosen.
        let guessed = self.guessed(&(name.to_owned(), milliseconds(arrived)), mark_of(&folders));
        let reason = filing::reason(by, &choice.path, guessed);
        let guess = guessed.map(|guessed| log::Guess {
            folder: guessed.path.clone(),
            sure: guessed.sure,
            by_itself: by == By::Sift,
        });
        let moved = filing::file_into(log, &file, &choice.path, keep_both, &reason, guess.as_ref());
        let action = moved.map_err(|error| Refused {
            message: why_not_filed(&error, &choice.name),
            in_the_way: matches!(error, log::Error::InTheWay(_)),
        })?;
        if let Some(arrived) = arrived {
            self.filed.insert(action.id, arrived);
        }
        let kept_as = action.to.file_name().map(|kept| kept.to_string_lossy().into_owned());
        Ok(Filed {
            action: action.id,
            renamed: kept_as.filter(|kept| kept != name),
            name: name.to_owned(),
            folder: choice,
            arrived: milliseconds(arrived),
        })
    }

    /// Files a file as `file` does, when it is not the panel that asks: a notification's button, or Sift itself
    /// when it moves a file on a sure guess. The panel has not seen the move, so it is kept for `take_unseen`. The
    /// error is one plain line.
    pub fn file_unseen(&mut self, log: &mut ActionLog, name: &str, folder: &Path, by: By) -> Result<u64, String> {
        let filed = (self.file_by(log, name, folder, false, by)).map_err(|refused| refused.message)?;
        let action = filed.action;
        self.unseen.push(filed);
        Ok(action)
    }

    /// The moves made away from the panel since this was last asked. They are handed over once: the panel gives
    /// each its filed line, with Undo, until it closes.
    pub fn take_unseen(&mut self) -> Vec<Filed> {
        // `take` hands over the list and leaves an empty one in its place.
        std::mem::take(&mut self.unseen)
    }

    /// Puts a filed file back, through the action log, with the moment it had arrived at: it takes its old place in
    /// the list, and is not a new file because it came back. The error is one plain line for the row.
    pub fn undo(&mut self, log: &mut ActionLog, action: u64) -> Result<(), String> {
        let undone = log.undo(action).map_err(|error| why_not_undone(&error))?;
        if let Some(arrived) = self.filed.remove(&action) {
            waiting::set_arrived(&undone.to, arrived);
        }
        // Undone before the panel saw it: there is no line to show.
        self.unseen.retain(|filed| filed.action != action);
        Ok(())
    }

    /// Skips the file called `name`: "later". It stays where it is, and joins the older downloads.
    pub fn skip(&mut self, name: &str, now: SystemTime) -> Result<(), String> {
        let file = self.find(name, now)?;
        self.aside.skip([&file]).map_err(not_remembered)
    }

    /// Takes a skip back: the file is new again.
    pub fn unskip(&mut self, name: &str, now: SystemTime) -> Result<(), String> {
        let file = self.find(name, now)?;
        self.aside.unskip(&file).map_err(not_remembered)
    }

    /// Hides the file called `name`: "not for a while". It stays where it is, and is listed apart.
    pub fn hide(&mut self, name: &str, now: SystemTime) -> Result<(), String> {
        let file = self.find(name, now)?;
        self.aside.hide([&file], now).map_err(not_remembered)
    }

    /// Hides every older download at once. Gives the names of the files it hid, which is what Undo needs.
    pub fn hide_older(&mut self, now: SystemTime) -> Result<Vec<String>, String> {
        let files = self.look(now).map_err(|stuck| stuck.message)?;
        let older: Vec<&Waiting> = files
            .iter()
            .filter(|file| self.is_older(file) && !self.aside.is_hidden(file))
            .collect();
        let names = older.iter().map(|file| file.name.clone()).collect();
        self.aside.hide(older, now).map_err(not_remembered)?;
        Ok(names)
    }

    /// Shows hidden files again, by name. They come back among the older downloads. A name that is not in the
    /// watched folder any more is passed over.
    pub fn unhide(&mut self, names: &[String], now: SystemTime) -> Result<(), String> {
        let files = self.look(now).map_err(|stuck| stuck.message)?;
        self.aside
            .show(files.iter().filter(|file| names.contains(&file.name)))
            .map_err(not_remembered)
    }

    /// The path of the file called `name` in the watched folder. Refuses anything that is not a plain file name,
    /// such as `../notes.txt`, so that the page can only ever name a file in that one folder.
    pub fn in_watched(&self, name: &str) -> Result<PathBuf, String> {
        let mut parts = Path::new(name).components();
        match (parts.next(), parts.next()) {
            (Some(Component::Normal(only)), None) if only == name => Ok(self.places.watched.join(name)),
            _ => Err(format!("{name} is not a file in the watched folder.")),
        }
    }

    /// Every file in the watched folder, newest first, with the list of files put aside brought up to date.
    fn look(&mut self, now: SystemTime) -> Result<Vec<Waiting>, Stuck> {
        let files = waiting::waiting(&self.places.watched).map_err(|error| self.cannot_watch(&error))?;
        let since = self.places.since;
        // A skip only matters for a file that would be new without it.
        self.aside
            .tidy(&files, now, self.places.hide_for, |file| !was_there_before(file, since));
        Ok(files)
    }

    /// The file called `name` in the watched folder, as it is now.
    fn find(&mut self, name: &str, now: SystemTime) -> Result<Waiting, String> {
        self.in_watched(name)?;
        let files = self.look(now).map_err(|stuck| stuck.message)?;
        files
            .into_iter()
            .find(|file| file.name == name)
            .ok_or_else(|| "This file is no longer there.".to_owned())
    }

    /// Whether a file is an older download: it was there before Sift was switched on, or it was put aside.
    fn is_older(&self, file: &Waiting) -> bool {
        was_there_before(file, self.places.since) || self.aside.contains(file)
    }

    /// A file as the view shows it: with the folders offered for it, and what a model said about it. `mark` is the
    /// mark of `folders`.
    fn row(&self, file: Waiting, folders: &[Folder], mark: u64, now: SystemTime) -> Row {
        let arrived = milliseconds(file.arrived);
        let mut choices = order::choices(folders, &file.name);
        let key = (file.name, arrived);
        let ask = self.worth_asking(&key, &choices, mark, now);
        if let Some(guessed) = self.guessed(&key, mark)
            && let Some(place) = choices.iter().position(|choice| choice.path == guessed.path)
        {
            // The folder the model guessed comes first.
            let mut choice = choices.remove(place);
            choice.model = Some(order::Said {
                sure: guessed.sure,
                reason: guessed.reason.clone(),
            });
            choices.insert(0, choice);
        }
        Row {
            choices,
            arrived,
            asking: self.asked.get(&key) == Some(&Asked::Asking) || self.waits(&key),
            ask,
            path: file.path,
            name: key.0,
            size: file.size,
        }
    }

    /// The folders to file into, read from the disk now. Never empty.
    fn folders(&self) -> Result<Vec<Folder>, Stuck> {
        if let Some(problem) = &self.settings_problem {
            return Err(Stuck::in_settings(problem, "Fix it in the file, then open Settings."));
        }
        if self.places.folders.is_empty() {
            return Err(Stuck::in_settings(
                "Sift has no folder to move files into.",
                "Add one in Settings, under Sift.",
            ));
        }

        let offered = folders::offered(&self.places.folders);
        // A line of the list that cannot be used only stops Sift when it leaves nothing to offer.
        if !offered.folders.is_empty() {
            return Ok(offered.folders);
        }
        // The first line that could not be used says why.
        let lines = self.places.folders.iter().zip(offered.problems);
        let problem = lines
            .into_iter()
            .find_map(|(line, problem)| Some((&line.path, problem?)));
        Err(match problem {
            Some((folder, error)) if error.kind() == io::ErrorKind::NotFound => Stuck::in_settings(
                format!("Could not find the folder: {}", folder.display()),
                CHECK_FOLDERS,
            ),
            Some((folder, error)) => cannot_look(folder, &error),
            None => Stuck::elsewhere(
                format!("{} has no folders in it.", self.places.folders[0].path.display()),
                "Make a folder in it.",
            ),
        })
    }

    /// Why the watched folder could not be read.
    fn cannot_watch(&self, error: &io::Error) -> Stuck {
        let folder = &self.places.watched;
        match error.kind() {
            io::ErrorKind::NotFound => Stuck::in_settings(
                format!("Could not find the watched folder: {}", folder.display()),
                "Choose another in Settings, under Sift.",
            ),
            _ => cannot_look(folder, error),
        }
    }
}

/// Why a folder that is there could not be read.
fn cannot_look(folder: &Path, error: &io::Error) -> Stuck {
    let folder = folder.display();
    match error.kind() {
        // What macOS answers when the person said no to its question about a protected folder, such as Downloads
        // or a folder kept in the cloud.
        io::ErrorKind::PermissionDenied => Stuck::elsewhere(
            format!("Shelf does not have permission to look in {folder}."),
            if cfg!(target_os = "macos") {
                "Allow it in System Settings, under Privacy & Security, then Files and Folders."
            } else {
                ""
            },
        ),
        _ => Stuck::elsewhere(format!("Shelf cannot look in {folder}: {error}"), ""),
    }
}

/// Where a filed file is now: the place the action with this id moved it to.
pub fn filed(log: &ActionLog, action: u64) -> Result<PathBuf, String> {
    let actions = log
        .actions()
        .map_err(|error| format!("Shelf could not read its log: {error}"))?;
    actions
        .into_iter()
        .find(|written| written.id == action && written.undoes.is_none())
        .map(|written| written.to)
        .ok_or_else(|| "This move is not in the log any more.".to_owned())
}

/// One number that stands for a list of folders: their names, paths and keywords, in the list's order. Two lists
/// with the same mark are the same list. It is how an answer remembers which folders it was given for, without
/// keeping a copy of them for every file.
fn mark_of(folders: &[Folder]) -> u64 {
    let mut hasher = DefaultHasher::new();
    folders.hash(&mut hasher);
    hasher.finish()
}

/// Whether a file was there before Sift was switched on. A file with no known time counts as one that was.
fn was_there_before(file: &Waiting, since: SystemTime) -> bool {
    file.arrived.is_none_or(|arrived| arrived < since)
}

/// A moment in milliseconds since 1970, as the page counts time. 0 when the system did not say.
fn milliseconds(moment: Option<SystemTime>) -> u64 {
    moment
        .and_then(|moment| moment.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since_1970| {
            u64::try_from(since_1970.as_millis()).unwrap_or(u64::MAX)
        })
}

/// What to say when the list of files put aside could not be written. `#[allow]` because `map_err` hands the error
/// over whole.
#[allow(clippy::needless_pass_by_value)]
fn not_remembered(error: io::Error) -> String {
    format!("Shelf could not remember it: {error}")
}

/// Why a file was not filed, for the person: short, with the folder's name and no long path.
fn why_not_filed(error: &log::Error, folder: &str) -> String {
    match error {
        log::Error::InTheWay(_) => format!("{folder} already has a file with this name. Nothing was moved."),
        log::Error::OtherDisk { .. } => {
            format!("{folder} is on another disk, and Shelf cannot move files between disks yet.")
        }
        log::Error::Missing(_) => "This file is no longer there.".to_owned(),
        other => format!("Shelf could not move it: {other}"),
    }
}

fn why_not_undone(error: &log::Error) -> String {
    match error {
        log::Error::Missing(_) => "Could not undo: the file is no longer where Sift put it.".to_owned(),
        log::Error::InTheWay(_) => "Could not undo: a file with this name is already present.".to_owned(),
        log::Error::AlreadyUndone(_) => "This was already undone.".to_owned(),
        other => format!("Could not undo: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, time::Duration};

    use super::*;
    use crate::{modules::sift::config::Source, scratch::Scratch};

    /// A scratch Downloads folder, a scratch folder with three folders to file into, and the app's data folder.
    struct Desk {
        scratch: Scratch,
        downloads: PathBuf,
        /// The folder that holds the folders to file into.
        term: PathBuf,
        log: ActionLog,
    }

    const LONG_AGO: SystemTime = UNIX_EPOCH;

    impl Desk {
        fn new(test: &str) -> Self {
            let scratch = Scratch::new(test);
            let downloads = scratch.dir().join("Downloads");
            let term = scratch.dir().join("School/Autumn");
            fs::create_dir_all(&downloads).unwrap();
            for course in ["Chimie", "English", "Physique"] {
                fs::create_dir_all(term.join(course)).unwrap();
            }
            // A folder next to it, which the list does not name.
            fs::create_dir_all(scratch.dir().join("School/Spring/Old course")).unwrap();
            let log = ActionLog::new(&scratch.dir().join("data"));
            Self {
                scratch,
                downloads,
                term,
                log,
            }
        }

        fn download(&self, name: &str) -> PathBuf {
            let path = self.downloads.join(name);
            fs::write(&path, "contents").unwrap();
            path
        }

        /// Sift as it would start, with the files that arrived after `since` counted as new.
        fn sift(&self, since: SystemTime) -> Sift {
            let places = Places {
                watched: self.downloads.clone(),
                folders: vec![Source {
                    path: self.term.clone(),
                    inside: true,
                    name: String::new(),
                    keywords: Vec::new(),
                }],
                since,
                hide_for: Some(MONTH),
                notify: true,
                auto_move: false,
            };
            Sift::new(places, None, Aside::load(&self.scratch.dir().join("data")))
        }
    }

    const MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

    fn now() -> SystemTime {
        SystemTime::now()
    }

    fn in_a_while() -> SystemTime {
        now() + Duration::from_secs(3600)
    }

    /// The names of the new files and of the older ones.
    fn names(listing: &Listing) -> (Vec<&str>, Vec<&str>) {
        let (fresh, older, _) = all_names(listing);
        (fresh, older)
    }

    /// The names of the new files, of the older ones and of the hidden ones.
    fn all_names(listing: &Listing) -> (Vec<&str>, Vec<&str>, Vec<&str>) {
        fn of(rows: &[Row]) -> Vec<&str> {
            rows.iter().map(|row| row.name.as_str()).collect()
        }
        let Listing::Ready {
            fresh, older, hidden, ..
        } = listing
        else {
            panic!("nothing is listed: {listing:?}");
        };
        (
            of(fresh),
            of(older),
            hidden.iter().map(|file| file.name.as_str()).collect(),
        )
    }

    fn message(listing: Listing) -> Stuck {
        match listing {
            Listing::Stuck(stuck) => stuck,
            ready @ Listing::Ready { .. } => panic!("something is listed: {ready:?}"),
        }
    }

    #[test]
    fn a_file_is_listed_with_the_folders_to_file_into_and_the_named_one_first() {
        let desk = Desk::new("sift-list");
        let path = desk.download("Physique - labo 3.pdf");

        let listing = desk.sift(LONG_AGO).list(now());

        let Listing::Ready { fresh, older, hidden } = listing else {
            panic!("nothing is listed");
        };
        assert!(older.is_empty() && hidden.is_empty());
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].path, path);
        assert_eq!(fresh[0].name, "Physique - labo 3.pdf");
        assert_eq!(fresh[0].size, 8);
        assert!(fresh[0].arrived > 0);
        let offered: Vec<(&str, bool)> = fresh[0]
            .choices
            .iter()
            .map(|choice| (choice.name.as_str(), choice.named))
            .collect();
        assert_eq!(offered, [("Physique", true), ("Chimie", false), ("English", false)]);
        assert_eq!(fresh[0].choices[0].path, desk.term.join("Physique"));
    }

    #[test]
    fn files_from_before_sift_was_switched_on_are_the_older_ones() {
        let desk = Desk::new("sift-older");
        desk.download("scan_0042.pdf");

        assert_eq!(names(&desk.sift(LONG_AGO).list(now())), (vec!["scan_0042.pdf"], vec![]));
        assert_eq!(
            names(&desk.sift(in_a_while()).list(now())),
            (vec![], vec!["scan_0042.pdf"])
        );
    }

    #[test]
    fn a_file_with_no_known_time_counts_as_older() {
        let file = |arrived| Waiting {
            path: PathBuf::from("/downloads/a.pdf"),
            name: "a.pdf".to_owned(),
            size: 1,
            arrived,
        };
        let since = UNIX_EPOCH + Duration::from_secs(100);

        assert!(was_there_before(&file(None), since));
        assert!(was_there_before(
            &file(Some(UNIX_EPOCH + Duration::from_secs(99))),
            since
        ));
        assert!(!was_there_before(&file(Some(since)), since));
    }

    #[test]
    fn the_listing_reaches_the_page_in_the_shape_it_expects() {
        let chimie = Folder {
            name: "Chimie".into(),
            path: PathBuf::from("/school/Chimie"),
            keywords: vec![],
        };
        let ready = Listing::Ready {
            fresh: vec![Row {
                path: PathBuf::from("/downloads/a.pdf"),
                name: "a.pdf".into(),
                size: 3,
                arrived: 1000,
                choices: order::choices(&[chimie], "chimie.pdf"),
                asking: false,
                ask: false,
            }],
            older: vec![],
            hidden: vec![Hidden {
                name: "b.dmg".into(),
                arrived: 500,
            }],
        };
        let stuck = Listing::Stuck(Stuck::in_settings("What is wrong.", "What to do."));

        assert_eq!(
            serde_json::to_string(&ready).unwrap(),
            "{\"state\":\"ready\",\
             \"fresh\":[{\"path\":\"/downloads/a.pdf\",\"name\":\"a.pdf\",\"size\":3,\"arrived\":1000,\
             \"choices\":[{\"name\":\"Chimie\",\"path\":\"/school/Chimie\",\"place\":0,\"named\":true}],\
             \"asking\":false,\"ask\":false}],\
             \"older\":[],\
             \"hidden\":[{\"name\":\"b.dmg\",\"arrived\":500}]}"
        );
        assert_eq!(
            serde_json::to_string(&stuck).unwrap(),
            "{\"state\":\"stuck\",\"message\":\"What is wrong.\",\"hint\":\"What to do.\",\"inSettings\":true}"
        );
    }

    #[test]
    fn filing_moves_the_file_and_undo_brings_it_back() {
        let mut desk = Desk::new("sift-file");
        let path = desk.download("scan_0042.pdf");
        let mut sift = desk.sift(LONG_AGO);
        let arrived = waiting::arrived_at(&path);

        let line = sift
            .file(&mut desk.log, "scan_0042.pdf", &desk.term.join("English"), false)
            .unwrap();
        let action = line.action;
        assert_eq!(line.renamed, None);

        assert!(!path.exists());
        assert!(desk.term.join("English/scan_0042.pdf").exists());
        // Where Show in Finder looks for it.
        assert_eq!(
            filed(&desk.log, action).unwrap(),
            desk.term.join("English/scan_0042.pdf")
        );
        assert!(filed(&desk.log, action + 1).is_err());
        assert_eq!(names(&sift.list(now())), (vec![], vec![]));
        let written = &desk.log.actions().unwrap()[0];
        assert_eq!((written.id, written.module.as_str()), (action, "sift"));

        // Long enough for a file that came back "just now" to be told from one that arrived before.
        std::thread::sleep(Duration::from_millis(30));
        sift.undo(&mut desk.log, action).unwrap();

        assert!(path.exists());
        assert_eq!(names(&sift.list(now())), (vec!["scan_0042.pdf"], vec![]));
        // It arrived when it first did, not when it was put back.
        assert_eq!(waiting::arrived_at(&path), arrived);
        assert_eq!(
            sift.undo(&mut desk.log, action).unwrap_err(),
            "This was already undone."
        );
    }

    #[test]
    fn a_move_made_away_from_the_panel_is_handed_to_it_once() {
        let mut desk = Desk::new("sift-file-unseen");
        desk.download("scan_0042.pdf");
        desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);

        let english = desk.term.join("English");
        let kept = (sift.file_unseen(&mut desk.log, "scan_0042.pdf", &english, By::Person)).unwrap();
        let undone = (sift.file_unseen(&mut desk.log, "lab.pdf", &english, By::Person)).unwrap();
        // Undone before the panel looked: no line for it.
        sift.undo(&mut desk.log, undone).unwrap();
        // A move the panel made itself is not one of them.
        sift.undo(&mut desk.log, kept).unwrap();
        let own = sift.file(&mut desk.log, "scan_0042.pdf", &english, false).unwrap();
        sift.undo(&mut desk.log, own.action).unwrap();
        let kept = (sift.file_unseen(&mut desk.log, "scan_0042.pdf", &english, By::Person)).unwrap();

        let unseen = sift.take_unseen();
        assert_eq!(unseen.len(), 1);
        assert_eq!((unseen[0].action, unseen[0].name.as_str()), (kept, "scan_0042.pdf"));
        assert_eq!(unseen[0].folder.path, english);
        assert!(sift.take_unseen().is_empty());
    }

    fn model() -> Model {
        Model {
            server: "http://localhost:1234".to_owned(),
            name: String::new(),
        }
    }

    /// Sift with a model to ask.
    fn asking(desk: &Desk, since: SystemTime) -> Sift {
        let mut sift = desk.sift(since);
        sift.asks(Some(model()));
        sift
    }

    fn row(sift: &mut Sift, name: &str) -> Row {
        let Listing::Ready { fresh, older, .. } = sift.list(now()) else {
            panic!("nothing is listed");
        };
        let mut rows = fresh.into_iter().chain(older);
        rows.find(|row| row.name == name).unwrap()
    }

    fn names_of(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_model_is_asked_once_about_a_file_in_view_whose_name_gives_no_guess() {
        let mut desk = Desk::new("sift-ask");
        desk.download("Physique - labo 3.pdf");
        desk.download("devoir 4.docx");
        // An older download: it is asked about as a new file is.
        let mut sift = asking(&desk, in_a_while());
        let both = names_of(&["Physique - labo 3.pdf", "devoir 4.docx"]);

        // Nothing is asked until a card is in view. The file that names Physique never reaches the model.
        assert!(sift.next_to_ask().is_none());
        assert!(row(&mut sift, "devoir 4.docx").ask);
        assert!(!row(&mut sift, "Physique - labo 3.pdf").ask);
        assert!(sift.in_view(&both, now()));

        // One worker goes through the line. Meanwhile the card says so, and the file does not join twice.
        assert!(sift.needs_worker());
        assert!(!sift.needs_worker());
        let waits = row(&mut sift, "devoir 4.docx");
        assert!(waits.asking && !waits.ask);
        assert!(!sift.in_view(&both, now()));
        let ask = sift.next_to_ask().unwrap();
        assert_eq!(
            (ask.name.as_str(), ask.size, ask.folders.len()),
            ("devoir 4.docx", 8, 3)
        );
        assert!(row(&mut sift, "devoir 4.docx").asking);
        assert!(!sift.in_view(&both, now()));
        assert!(sift.next_to_ask().is_none());

        // The folder the model guessed comes first, with what it said.
        let guessed = Guessed {
            path: desk.term.join("Physique"),
            sure: true,
            reason: "kinematics is a physics topic".to_owned(),
        };
        sift.answered(ask.key, Ok(Some(guessed)), &ask.folders, &model(), now());
        let answered = row(&mut sift, "devoir 4.docx");
        assert!(!answered.asking && !answered.ask);
        assert_eq!(answered.choices[0].name, "Physique");
        assert!(!answered.choices[0].named);
        assert!(answered.choices[0].model.as_ref().unwrap().sure);
        assert!(answered.choices[1..].iter().all(|choice| choice.model.is_none()));
        assert!(!sift.in_view(&both, now()));
        assert!(!sift.needs_worker());

        // The log keeps what the model said, also when the person chose another folder.
        let filed = sift
            .file(&mut desk.log, "devoir 4.docx", &desk.term.join("English"), false)
            .unwrap();
        assert_eq!(
            desk.log.actions().unwrap()[0].reason,
            "You chose English. The model said Physique: kinematics is a physics topic"
        );
        let kept = desk.log.actions().unwrap()[0].guess.clone().unwrap();
        assert!(kept.folder.ends_with("Physique") && !kept.by_itself);
        // Put back, the file still has its answer.
        sift.undo(&mut desk.log, filed.action).unwrap();
        assert!(row(&mut sift, "devoir 4.docx").choices[0].model.is_some());
    }

    #[test]
    fn the_cards_in_view_are_asked_about_first_and_a_card_that_left_the_view_is_not() {
        let desk = Desk::new("sift-ask-line");
        for name in ["a.pdf", "b.pdf", "c.pdf", "new.pdf"] {
            desk.download(name);
        }
        let mut sift = asking(&desk, LONG_AGO);
        let arrived = row(&mut sift, "new.pdf");

        assert!(sift.in_view(&names_of(&["a.pdf", "b.pdf"]), now()));
        // A file that just arrived joins the line with no card in view.
        assert!(sift.arrived(&[&arrived], now()));
        // The view moved on before any of them had its turn. Not a file of the watched folder: passed over.
        assert!(sift.in_view(&names_of(&["c.pdf", "b.pdf", "../outside.txt"]), now()));

        assert!(sift.news_waits());
        let line: Vec<(String, bool)> = std::iter::from_fn(|| sift.next_to_ask())
            .map(|ask| (ask.name, ask.news))
            .collect();
        assert_eq!(
            line,
            [
                ("c.pdf".to_owned(), false),
                ("b.pdf".to_owned(), false),
                ("new.pdf".to_owned(), true)
            ]
        );
        // The card that left the view is asked about when it comes back.
        assert!(row(&mut sift, "a.pdf").ask);

        // With no model, nothing is worth asking about.
        sift.asks(None);
        assert!(!row(&mut sift, "a.pdf").ask);
        assert!(!sift.in_view(&names_of(&["a.pdf"]), now()));
    }

    #[test]
    fn a_file_the_model_gave_no_answer_for_is_asked_about_again_later_or_with_another_model() {
        let desk = Desk::new("sift-ask-again");
        desk.download("devoir 4.docx");
        desk.download("scan_0042.pdf");
        let mut sift = asking(&desk, LONG_AGO);
        let start = now();
        let both = names_of(&["devoir 4.docx", "scan_0042.pdf"]);

        // After no answer, the file that waited is not asked about either.
        assert!(sift.in_view(&both, start));
        let ask = sift.next_to_ask().unwrap();
        sift.answered(ask.key, Err(()), &ask.folders, &model(), start);
        assert!(sift.next_to_ask().is_none());

        assert!(!sift.in_view(&both, start + Duration::from_secs(59)));
        assert!(sift.in_view(&both, start + ASK_AGAIN));
        let ask = sift.next_to_ask().unwrap();
        sift.answered(ask.key, Err(()), &ask.folders, &model(), start);
        assert!(!sift.in_view(&both, start));
        // Another model is asked at once.
        sift.asks(Some(Model {
            name: "small-one".to_owned(),
            ..model()
        }));
        assert!(sift.in_view(&both, start));
    }

    #[test]
    fn a_file_is_asked_about_again_when_a_folder_or_a_keyword_changes() {
        let mut desk = Desk::new("sift-ask-folders-change");
        desk.download("plan de cours.pdf");
        let mut sift = asking(&desk, LONG_AGO);
        let name = names_of(&["plan de cours.pdf"]);
        // Asks about the file, and has the model answer with this folder, not sure.
        let answer = |sift: &mut Sift, folder: &str| {
            assert!(sift.in_view(&name, now()));
            let ask = sift.next_to_ask().unwrap();
            let guessed = Guessed {
                path: desk.term.join(folder),
                sure: false,
                reason: "a course plan".to_owned(),
            };
            sift.answered(ask.key, Ok(Some(guessed)), &ask.folders, &model(), now());
        };

        answer(&mut sift, "Physique");
        let answered = row(&mut sift, "plan de cours.pdf");
        assert_eq!(answered.choices[0].name, "Physique");
        assert!(answered.choices[0].model.is_some() && !answered.ask);
        // The same folders: not asked about twice.
        assert!(!sift.in_view(&name, now()));

        // A keyword is added to a folder, as the settings window does it: a line that names the folder alone.
        let mut places = sift.places.clone();
        places.folders.push(Source {
            path: desk.term.join("English"),
            inside: false,
            name: String::new(),
            keywords: vec!["anglais".to_owned()],
        });
        assert!(sift.set(places, None));

        // The answer was for the folders as they were: it does not show, and the file is worth asking about again.
        let changed = row(&mut sift, "plan de cours.pdf");
        assert!(changed.ask && !changed.asking);
        assert!(changed.choices.iter().all(|choice| choice.model.is_none()));
        answer(&mut sift, "English");
        let answered = row(&mut sift, "plan de cours.pdf");
        assert_eq!(answered.choices[0].name, "English");
        assert!(answered.choices[0].model.is_some() && !answered.ask);

        // A folder made on the disk counts too. A move made before the new answer says nothing of the old one.
        fs::create_dir(desk.term.join("Histoire")).unwrap();
        assert!(row(&mut sift, "plan de cours.pdf").ask);
        sift.file(&mut desk.log, "plan de cours.pdf", &desk.term.join("Chimie"), false)
            .unwrap();
        assert_eq!(desk.log.actions().unwrap()[0].reason, "You chose Chimie");
    }

    #[test]
    fn a_file_of_the_same_name_in_the_folder_gives_one_plain_line_and_nothing_moves() {
        let mut desk = Desk::new("sift-file-in-the-way");
        let path = desk.download("lab.pdf");
        fs::write(desk.term.join("Chimie/lab.pdf"), "already there").unwrap();

        let mut sift = desk.sift(LONG_AGO);
        let refused = sift
            .file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"), false)
            .unwrap_err();

        assert_eq!(
            refused.message,
            "Chimie already has a file with this name. Nothing was moved."
        );
        // The card offers to keep both.
        assert!(refused.in_the_way);
        assert_eq!(fs::read_to_string(&path).unwrap(), "contents");
        assert_eq!(
            fs::read_to_string(desk.term.join("Chimie/lab.pdf")).unwrap(),
            "already there"
        );
        assert!(desk.log.actions().unwrap().is_empty());

        // Kept next to it: its line says the name it has there.
        let kept = sift
            .file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"), true)
            .unwrap();
        assert_eq!(kept.renamed.as_deref(), Some("lab (1).pdf"));
        assert_eq!(
            fs::read_to_string(desk.term.join("Chimie/lab.pdf")).unwrap(),
            "already there"
        );
    }

    #[test]
    fn a_folder_that_is_gone_gives_one_plain_line_and_nothing_moves() {
        let mut desk = Desk::new("sift-file-folder-gone");
        let path = desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);
        // The folder was there when the row was drawn, and is removed before the click.
        fs::remove_dir(desk.term.join("Chimie")).unwrap();

        let refused = sift.file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"), false);

        assert_eq!(refused.unwrap_err().message, "Chimie is not in the list of folders.");
        assert!(path.exists());
    }

    #[test]
    fn a_file_that_left_the_watched_folder_gives_one_plain_line() {
        let mut desk = Desk::new("sift-file-gone");

        let refused = desk
            .sift(LONG_AGO)
            .file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"), false);

        assert_eq!(refused.unwrap_err().message, "This file is no longer there.");
    }

    #[test]
    fn the_other_errors_read_as_plain_lines_too() {
        let other_disk = log::Error::OtherDisk {
            from: PathBuf::from("/a/lab.pdf"),
            to: PathBuf::from("/b/Chimie/lab.pdf"),
        };

        assert_eq!(
            why_not_filed(&other_disk, "Chimie"),
            "Chimie is on another disk, and Shelf cannot move files between disks yet."
        );
        assert_eq!(
            why_not_undone(&log::Error::Missing(PathBuf::from("/b/Chimie/lab.pdf"))),
            "Could not undo: the file is no longer where Sift put it."
        );
        assert_eq!(
            why_not_undone(&log::Error::InTheWay(PathBuf::from("/a/lab.pdf"))),
            "Could not undo: a file with this name is already present."
        );
    }

    #[test]
    fn the_page_can_only_name_a_file_in_the_watched_folder_and_a_folder_of_the_list() {
        let mut desk = Desk::new("sift-file-names-only");
        let outside = desk.scratch.file("outside.txt", "not a download");
        desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);

        for name in ["../outside.txt", "/etc/hosts", "sub/lab.pdf", "lab.pdf/", "..", ""] {
            assert!(sift.in_watched(name).is_err(), "{name:?} was let through");
            assert!(
                sift.file(&mut desk.log, name, &desk.term.join("Chimie"), false)
                    .is_err()
            );
        }
        // A folder that is there, but that the list does not give: next to the one it names, that one itself, a
        // way around to a folder it does give, a name with no path, and nothing.
        let school = desk.scratch.dir().join("School");
        for folder in [
            school.join("Spring/Old course"),
            desk.term.clone(),
            desk.term.join("Chimie/../English"),
            PathBuf::from("Chimie"),
            PathBuf::new(),
        ] {
            assert!(
                sift.file(&mut desk.log, "lab.pdf", &folder, false).is_err(),
                "{folder:?}"
            );
        }

        assert_eq!(sift.in_watched("lab.pdf").unwrap(), desk.downloads.join("lab.pdf"));
        assert!(outside.exists());
        assert!(desk.downloads.join("lab.pdf").exists());
        assert!(desk.log.actions().unwrap().is_empty());
    }

    #[test]
    fn a_skipped_file_joins_the_older_downloads_even_after_a_restart() {
        let desk = Desk::new("sift-skip");
        let path = desk.download("installer.dmg");
        desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);

        sift.skip("installer.dmg", now()).unwrap();

        assert_eq!(names(&sift.list(now())), (vec!["lab.pdf"], vec!["installer.dmg"]));
        // The file itself is left alone.
        assert!(path.exists());
        // A new start reads the list of files put aside again.
        let mut restarted = desk.sift(LONG_AGO);
        assert_eq!(names(&restarted.list(now())), (vec!["lab.pdf"], vec!["installer.dmg"]));

        // Undo: it is a new file again.
        restarted.unskip("installer.dmg", now()).unwrap();
        assert_eq!(names(&restarted.list(now())).1, [] as [&str; 0]);
        assert_eq!(names(&restarted.list(now())).0.len(), 2);
    }

    #[test]
    fn a_hidden_file_is_listed_apart_and_shown_again_as_an_older_download() {
        let desk = Desk::new("sift-hide");
        let path = desk.download("installer.dmg");
        desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);

        sift.hide("installer.dmg", now()).unwrap();

        assert_eq!(
            all_names(&sift.list(now())),
            (vec!["lab.pdf"], vec![], vec!["installer.dmg"])
        );
        assert!(path.exists());
        assert_eq!(
            all_names(&desk.sift(LONG_AGO).list(now())),
            (vec!["lab.pdf"], vec![], vec!["installer.dmg"])
        );

        // Show: it comes back with the older downloads, not as a new file.
        sift.unhide(&["installer.dmg".to_owned(), "not there.pdf".to_owned()], now())
            .unwrap();
        assert_eq!(
            all_names(&sift.list(now())),
            (vec!["lab.pdf"], vec!["installer.dmg"], vec![])
        );
    }

    #[test]
    fn a_hidden_file_comes_back_by_itself_when_its_time_has_run_out() {
        let desk = Desk::new("sift-hide-runs-out");
        desk.download("installer.dmg");
        let mut sift = desk.sift(LONG_AGO);
        let hidden_at = now();
        sift.hide("installer.dmg", hidden_at).unwrap();

        let almost = hidden_at + MONTH - Duration::from_secs(60);
        assert_eq!(all_names(&sift.list(almost)).2, ["installer.dmg"]);

        assert_eq!(
            all_names(&sift.list(hidden_at + MONTH)),
            (vec![], vec!["installer.dmg"], vec![])
        );
    }

    #[test]
    fn hide_all_takes_the_older_downloads_leaves_the_new_files_and_can_be_undone() {
        let desk = Desk::new("sift-hide-older");
        desk.download("old one.pdf");
        desk.download("old two.pdf");
        desk.download("old hidden.pdf");

        let mut sift = desk.sift(in_a_while());
        sift.hide("old hidden.pdf", now()).unwrap();
        assert_eq!(names(&sift.list(now())).1.len(), 2);

        // The file that was hidden already is not in what Hide all did, so Undo leaves it hidden.
        let mut hid = sift.hide_older(now()).unwrap();
        hid.sort();
        assert_eq!(hid, ["old one.pdf", "old two.pdf"]);
        assert_eq!(all_names(&sift.list(now())).2.len(), 3);
        assert_eq!(names(&sift.list(now())), (vec![], vec![]));

        sift.unhide(&hid, now()).unwrap();
        assert_eq!(names(&sift.list(now())).1.len(), 2);
        assert_eq!(all_names(&sift.list(now())).2, ["old hidden.pdf"]);

        // The same files, had they been new: Hide all leaves them. A skipped one is an older download, and goes.
        let other = Desk::new("sift-hide-older-new");
        other.download("new.pdf");
        other.download("skipped.pdf");
        let mut sift = other.sift(LONG_AGO);
        sift.skip("skipped.pdf", now()).unwrap();
        assert_eq!(sift.hide_older(now()).unwrap(), ["skipped.pdf"]);
        assert_eq!(
            all_names(&sift.list(now())),
            (vec!["new.pdf"], vec![], vec!["skipped.pdf"])
        );
    }

    #[test]
    fn with_no_folder_set_the_view_says_how_to_set_one_and_downloads_is_not_read() {
        let desk = Desk::new("sift-not-set");
        let places = Places {
            // A folder that is not there: reading it would be an error of its own.
            watched: desk.scratch.dir().join("nowhere"),
            folders: Vec::new(),
            since: LONG_AGO,
            hide_for: None,
            notify: true,
            auto_move: false,
        };
        let mut sift = Sift::new(places, None, Aside::load(desk.scratch.dir()));

        let stuck = message(sift.list(now()));

        assert_eq!(stuck.message, "Sift has no folder to move files into.");
        assert!(stuck.hint.contains("Settings"), "{}", stuck.hint);
        assert!(stuck.in_settings);
    }

    #[test]
    fn settings_that_could_not_be_read_are_reported_before_anything_else() {
        let desk = Desk::new("sift-settings-problem");
        let mut sift = desk.sift(LONG_AGO);
        sift.settings_problem = Some("settings.json could not be read: expected `,` at line 4 column 3.".into());

        let stuck = message(sift.list(now()));

        assert!(stuck.message.starts_with("settings.json could not be read"));
        assert!(stuck.in_settings);
    }

    #[test]
    fn a_list_that_gives_no_folder_is_said_in_one_line() {
        let desk = Desk::new("sift-folders-problems");
        let mut sift = desk.sift(LONG_AGO);

        // The folder is there, with nothing in it yet.
        for course in ["Chimie", "English", "Physique"] {
            fs::remove_dir(desk.term.join(course)).unwrap();
        }
        let stuck = message(sift.list(now()));
        assert!(
            stuck.message.ends_with("Autumn has no folders in it."),
            "{}",
            stuck.message
        );
        assert!(!stuck.in_settings);

        fs::remove_dir(&desk.term).unwrap();
        let stuck = message(sift.list(now()));
        assert!(
            stuck.message.starts_with("Could not find the folder: "),
            "{}",
            stuck.message
        );
        assert!(stuck.in_settings);
    }

    #[test]
    fn a_watched_folder_that_is_gone_is_said_in_one_line() {
        let desk = Desk::new("sift-watched-gone");
        let mut sift = desk.sift(LONG_AGO);
        fs::remove_dir(&desk.downloads).unwrap();

        let stuck = message(sift.list(now()));

        assert!(
            stuck.message.starts_with("Could not find the watched folder: "),
            "{}",
            stuck.message
        );
        assert!(stuck.hint.contains("Settings"));
        assert!(sift.hide_older(now()).is_err());
    }
}
