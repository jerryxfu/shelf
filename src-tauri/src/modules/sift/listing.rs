//! What the Sift view shows, and what its buttons do. Plain Rust: the commands in `commands.rs` only pass things on.
//!
//! Nothing is kept between two looks except the list of files put aside. Each look reads the watched folder and the
//! folders to file into again, so the view is never behind what is on disk. When to look is not decided here: the
//! page asks, and `watch.rs` tells it of a change in the watched folder.
//!
//! A file in the watched folder is in one of three lists:
//!
//! - **new**: it arrived since Sift was switched on, and was not put aside;
//! - **older**: it was there before, or it was skipped ("later");
//! - **hidden**: it was hidden ("not for a while"), and comes back among the older ones when its time runs out.

use std::{
    collections::HashMap,
    io,
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use super::{
    aside::Aside,
    config::Places,
    filing,
    folders::{self, Folder},
    order::{self, Choice},
    waiting::{self, Waiting},
};
use crate::log::{self, ActionLog};

/// Sift while it runs: where it looks, where it files, and what was put aside.
pub struct Sift {
    places: Places,
    /// What is wrong with the settings, when they could not be read. Nothing is listed until that is fixed.
    settings_problem: Option<String>,
    aside: Aside,
    /// When each file Sift filed had arrived, by the id of the move in the action log. Undo gives the file that
    /// moment back. Kept until Shelf quits: an Undo only exists while the panel that filed the file is open.
    filed: HashMap<u64, SystemTime>,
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
    /// Every folder to file into, the ones named in the file's name first.
    pub choices: Vec<Choice>,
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

        let (mut fresh, mut older, mut hidden) = (Vec::new(), Vec::new(), Vec::new());
        for file in files {
            if self.aside.is_hidden(&file) {
                hidden.push(Hidden {
                    arrived: milliseconds(file.arrived),
                    name: file.name,
                });
            } else if self.is_older(&file) {
                older.push(row(file, &folders));
            } else {
                fresh.push(row(file, &folders));
            }
        }
        Listing::Ready { fresh, older, hidden }
    }

    /// Files the waiting file called `name` into `folder`. Gives the id of the action in the log, which is what
    /// Undo needs. The error is one plain line for the row.
    ///
    /// The page names the file by its name, never by a path: it is in the watched folder. The folder must be one of
    /// those the list gives now, whatever the page says.
    pub fn file(&mut self, log: &mut ActionLog, name: &str, folder: &Path) -> Result<u64, String> {
        let file = self.in_watched(name)?;
        let folders = self.folders().map_err(|stuck| stuck.message)?;
        let Some(folder) = folders.iter().find(|offered| offered.path == folder) else {
            let gone = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
            return Err(format!("{gone} is not one of Sift's folders. Nothing was moved."));
        };

        let arrived = waiting::arrived_at(&file);
        let action =
            filing::file_into(log, &file, &folder.path).map_err(|error| why_not_filed(&error, &folder.name))?;
        if let Some(arrived) = arrived {
            self.filed.insert(action.id, arrived);
        }
        Ok(action.id)
    }

    /// Puts a filed file back, through the action log, with the moment it had arrived at: it takes its old place in
    /// the list, and is not a new file because it came back. The error is one plain line for the row.
    pub fn undo(&mut self, log: &mut ActionLog, action: u64) -> Result<(), String> {
        let undone = log.undo(action).map_err(|error| why_not_undone(&error))?;
        if let Some(arrived) = self.filed.remove(&action) {
            waiting::set_arrived(&undone.to, arrived);
        }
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

    /// The folders to file into, read from the disk now. Never empty.
    fn folders(&self) -> Result<Vec<Folder>, Stuck> {
        if let Some(problem) = &self.settings_problem {
            return Err(Stuck::in_settings(problem, "Fix it in the file, then open Settings."));
        }
        if self.places.folders.is_empty() {
            return Err(Stuck::in_settings(
                "No folder to file into is set.",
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
            Some((folder, error)) if error.kind() == io::ErrorKind::NotFound => {
                Stuck::in_settings(format!("This folder is not there: {}", folder.display()), CHECK_FOLDERS)
            }
            Some((folder, error)) => cannot_look(folder, &error),
            None => Stuck::elsewhere(
                format!("{} has no folders yet.", self.places.folders[0].path.display()),
                "Make a folder in it.",
            ),
        })
    }

    /// Why the watched folder could not be read.
    fn cannot_watch(&self, error: &io::Error) -> Stuck {
        let folder = &self.places.watched;
        match error.kind() {
            io::ErrorKind::NotFound => Stuck::in_settings(
                format!("The folder to watch is not there: {}", folder.display()),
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
            format!("Shelf is not allowed to look in {folder}."),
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

/// Whether a file was there before Sift was switched on. A file with no known time counts as one that was.
fn was_there_before(file: &Waiting, since: SystemTime) -> bool {
    file.arrived.is_none_or(|arrived| arrived < since)
}

fn row(file: Waiting, folders: &[Folder]) -> Row {
    Row {
        choices: order::choices(folders, &file.name),
        arrived: milliseconds(file.arrived),
        path: file.path,
        name: file.name,
        size: file.size,
    }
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
        log::Error::Missing(_) => "The file is no longer where Sift put it, so it cannot be moved back.".to_owned(),
        log::Error::InTheWay(_) => {
            "A file with this name is back where this one came from, so it stays where it is.".to_owned()
        }
        log::Error::AlreadyUndone(_) => "This was already undone.".to_owned(),
        other => format!("Shelf could not move it back: {other}"),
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
             \"choices\":[{\"name\":\"Chimie\",\"path\":\"/school/Chimie\",\"place\":0,\"named\":true}]}],\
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

        let action = sift
            .file(&mut desk.log, "scan_0042.pdf", &desk.term.join("English"))
            .unwrap();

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
    fn a_file_of_the_same_name_in_the_folder_gives_one_plain_line_and_nothing_moves() {
        let mut desk = Desk::new("sift-file-in-the-way");
        let path = desk.download("lab.pdf");
        fs::write(desk.term.join("Chimie/lab.pdf"), "already there").unwrap();

        let refused = desk
            .sift(LONG_AGO)
            .file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"));

        assert_eq!(
            refused.unwrap_err(),
            "Chimie already has a file with this name. Nothing was moved."
        );
        assert_eq!(fs::read_to_string(path).unwrap(), "contents");
        assert_eq!(
            fs::read_to_string(desk.term.join("Chimie/lab.pdf")).unwrap(),
            "already there"
        );
        assert!(desk.log.actions().unwrap().is_empty());
    }

    #[test]
    fn a_folder_that_is_gone_gives_one_plain_line_and_nothing_moves() {
        let mut desk = Desk::new("sift-file-folder-gone");
        let path = desk.download("lab.pdf");
        let mut sift = desk.sift(LONG_AGO);
        // The folder was there when the row was drawn, and is removed before the click.
        fs::remove_dir(desk.term.join("Chimie")).unwrap();

        let refused = sift.file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"));

        assert_eq!(
            refused.unwrap_err(),
            "Chimie is not one of Sift's folders. Nothing was moved."
        );
        assert!(path.exists());
    }

    #[test]
    fn a_file_that_left_the_watched_folder_gives_one_plain_line() {
        let mut desk = Desk::new("sift-file-gone");

        let refused = desk
            .sift(LONG_AGO)
            .file(&mut desk.log, "lab.pdf", &desk.term.join("Chimie"));

        assert_eq!(refused.unwrap_err(), "This file is no longer there.");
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
            "The file is no longer where Sift put it, so it cannot be moved back."
        );
        assert_eq!(
            why_not_undone(&log::Error::InTheWay(PathBuf::from("/a/lab.pdf"))),
            "A file with this name is back where this one came from, so it stays where it is."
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
            assert!(sift.file(&mut desk.log, name, &desk.term.join("Chimie")).is_err());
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
            assert!(sift.file(&mut desk.log, "lab.pdf", &folder).is_err(), "{folder:?}");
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
        };
        let mut sift = Sift::new(places, None, Aside::load(desk.scratch.dir()));

        let stuck = message(sift.list(now()));

        assert_eq!(stuck.message, "No folder to file into is set.");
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
            stuck.message.ends_with("Autumn has no folders yet."),
            "{}",
            stuck.message
        );
        assert!(!stuck.in_settings);

        fs::remove_dir(&desk.term).unwrap();
        let stuck = message(sift.list(now()));
        assert!(
            stuck.message.starts_with("This folder is not there: "),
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
            stuck.message.starts_with("The folder to watch is not there: "),
            "{}",
            stuck.message
        );
        assert!(stuck.hint.contains("Settings"));
        assert!(sift.hide_older(now()).is_err());
    }
}
