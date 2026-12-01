//! Sift's page of the settings window: what it shows, and what its controls change. Plain Rust: the commands in
//! `commands.rs` only pass things on.
//!
//! The page shows the list of folders as cards. A card is a line of `"folders"` in the settings file, with one
//! difference. A line that only gives keywords to a folder found inside another is not a card: its keywords show
//! under that folder's button, on the card of the folder it is in. Saving writes it back as a line of its own, right
//! after that card's line.
//!
//! Everything is read from the settings file and from the disk each time, and written to the file at once. This
//! works with the module off too: the list can be set before Sift is switched on.

use std::{
    io,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::{
    MODULE,
    config::{self, Config, Entry, Source},
    folders, order,
};
use crate::settings;

/// Where things are on this machine.
pub struct Where<'a> {
    /// The app's data folder, with the settings file in it.
    pub data: &'a Path,
    /// The person's home folder, for a path written with `~`.
    pub home: Option<&'a Path>,
    /// The system's Downloads folder.
    pub downloads: &'a Path,
}

/// What the page shows.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// Why Sift's part of the settings cannot be read, when it cannot. Nothing can be changed here until the file
    /// is fixed by hand.
    pub problem: Option<String>,
    pub cards: Vec<Card>,
    pub watched: Watched,
    /// How many days a hidden file stays hidden. 0 means for good.
    pub hide_days: u32,
    /// Whether a notification says so when a new file has a guess.
    pub notify: bool,
    /// Whether a new file with a sure guess is moved without a click.
    pub auto_move: bool,
    /// Whether Shelf may post notifications at all. The command that answers the page fills it in: asking takes
    /// the system.
    pub may_notify: Option<crate::notify::State>,
}

impl Page {
    /// Whether something here needs the person: a folder that is not there, or settings that cannot be read. The
    /// gear in the panel and "Sift" in the window's sidebar get an orange dot for it.
    pub fn needs_a_look(&self) -> bool {
        self.problem.is_some() || self.watched.problem.is_some() || self.cards.iter().any(|card| card.problem.is_some())
    }
}

/// One card of the list. The page gets it from here, and gives the whole list back when something changes.
///
/// The first five values are the person's, and are saved. The others are read from the disk for the page, and
/// ignored when they come back.
///
/// The buttons the list gives are, in order: for each card with no problem, the folders found inside it, or the
/// folder itself. The page counts them that way, and gives each the colour of its place, as the panel does.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    /// The folder, as the settings file writes it.
    pub path: String,
    /// True: the folders inside it are filed into. False: the folder itself is.
    pub inside: bool,
    /// The name on its button. Empty means the folder's own name. For a folder by itself.
    pub name: String,
    /// For a folder by itself.
    pub keywords: Vec<String>,
    /// The folders found inside it, each with its keywords. For a folder of folders.
    pub found: Vec<Found>,

    /// The folder's own name: the end of its path.
    pub own_name: String,
    /// Why Sift cannot use this line, in one sentence. `None` when it can.
    pub problem: Option<String>,
}

/// A folder found inside another.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Found {
    /// Its own name, in the folder it is in.
    pub name: String,
    pub keywords: Vec<String>,

    /// The name on its button. The folder's own, unless the file gives it another by hand.
    pub label: String,
}

/// The folder new files arrive in.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Watched {
    /// The folder, with `~` for the home folder.
    pub path: String,
    /// The end of its path.
    pub name: String,
    /// Whether the person chose it. False for the system's Downloads folder.
    pub chosen: bool,
    /// Why Sift cannot use it, in one sentence.
    pub problem: Option<String>,
}

/// Reads the settings file and the folders it names, now.
pub fn read(at: &Where) -> Page {
    let config = match config::settings_in(at.data).and_then(|settings| config::read(&settings)) {
        Ok(config) => config,
        Err(problem) => {
            return Page {
                problem: Some(problem),
                ..Page::default()
            };
        }
    };

    // A line with no path says nothing. It is not a card, and the next change leaves it out of the file.
    let lines: Vec<(&Entry, Source)> = config
        .folders
        .iter()
        .filter_map(|entry| Some((entry, entry.source(at.home)?)))
        .collect();
    let sources: Vec<Source> = lines.iter().map(|(_, source)| source.clone()).collect();
    let offered = folders::offered(&sources);
    let usable = |line: usize| offered.problems[line].is_none();
    // A folder named alone that one of the folders of folders gives too: its line only says its keywords.
    let carried = |line: usize| {
        let folder = &sources[line];
        let holds = |(other, holder): (usize, &Source)| {
            holder.inside && usable(other) && folder.path.parent() == Some(holder.path.as_path())
        };
        !folder.inside && usable(line) && sources.iter().enumerate().any(holds)
    };

    let mut cards = Vec::new();
    for (line, (entry, source)) in lines.iter().enumerate() {
        if carried(line) {
            continue;
        }
        let mut card = Card {
            path: entry.path.trim().to_owned(),
            inside: entry.inside,
            name: entry.name.trim().to_owned(),
            keywords: entry.keywords.clone(),
            own_name: last(&source.path),
            problem: offered.problems[line].as_ref().map(why_not),
            ..Card::default()
        };
        if source.inside && usable(line) {
            let inside = (offered.folders.iter()).filter(|folder| folder.path.parent() == Some(source.path.as_path()));
            card.found = inside
                .map(|folder| Found {
                    name: last(&folder.path),
                    keywords: folder.keywords.clone(),
                    label: folder.name.clone(),
                })
                .collect();
        }
        cards.push(card);
    }

    let watched = config.watched(at.home, at.downloads);
    Page {
        problem: None,
        cards,
        watched: Watched {
            path: config::written(&watched, at.home),
            name: last(&watched),
            chosen: !config.watched_folder.trim().is_empty(),
            problem: (!watched.is_dir()).then(|| "Could not find the folder.".to_owned()),
        },
        hide_days: config.hide_days,
        notify: config.notify,
        auto_move: config.auto_move,
        may_notify: None,
    }
}

/// Saves the list of folders, as the page has it now: its order, what each card is, its name and its keywords.
pub fn set_cards(at: &Where, cards: &[Card]) -> Result<(), String> {
    change(at, |config| {
        config.folders = lines(cards, &config.folders, at.home);
        Ok(())
    })
}

/// Adds folders at the end of the list, each as a folder by itself. One that is not a folder, or that the list has
/// already, is left out: the error says so, and the others are still added.
pub fn add(at: &Where, folders: &[PathBuf]) -> Result<(), String> {
    let mut refused = None;
    change(at, |config| {
        for folder in folders {
            if !folder.is_dir() {
                refused = Some(format!("{} is not a folder.", last(folder)));
            } else if (config.folders.iter()).any(|entry| config::expand(entry.path.trim(), at.home) == *folder) {
                refused = Some(format!("{} is already on the list.", last(folder)));
            } else {
                config.folders.push(Entry {
                    path: config::written(folder, at.home),
                    ..Entry::default()
                });
            }
        }
        Ok(())
    })?;
    refused.map_or(Ok(()), Err)
}

/// Sets the folder new files arrive in. `None` is the system's Downloads folder.
pub fn set_watched(at: &Where, folder: Option<&Path>) -> Result<(), String> {
    change(at, |config| {
        config.watched_folder = match folder {
            Some(folder) if !folder.is_dir() => return Err(format!("{} is not a folder.", last(folder))),
            // Downloads is not written down: it stays right if the system's folder ever moves.
            Some(folder) if folder != at.downloads => config::written(folder, at.home),
            _ => String::new(),
        };
        Ok(())
    })
}

/// Sets how many days a hidden file stays hidden. 0 means for good.
pub fn set_hide_days(at: &Where, days: u32) -> Result<(), String> {
    change(at, |config| {
        config.hide_days = days;
        Ok(())
    })
}

/// Sets whether a notification says so when a new file has a guess.
pub fn set_notify(at: &Where, on: bool) -> Result<(), String> {
    change(at, |config| {
        config.notify = on;
        Ok(())
    })
}

/// Sets whether a new file with a sure guess is moved without a click.
pub fn set_auto_move(at: &Where, on: bool) -> Result<(), String> {
    change(at, |config| {
        config.auto_move = on;
        Ok(())
    })
}

/// Changes Sift's part of the settings file. The file is read again first, so that what was changed elsewhere since
/// is kept. Refuses when the file, or Sift's part of it, cannot be read: writing over it would wipe it.
fn change(at: &Where, edit: impl FnOnce(&mut Config) -> Result<(), String>) -> Result<(), String> {
    // `settings::update` only knows system errors, so ours travels inside one. It reads the same either way.
    let said = |problem: String| io::Error::new(io::ErrorKind::InvalidData, problem);
    settings::update(at.data, |settings| {
        let mut config = config::read(settings).map_err(said)?;
        edit(&mut config).map_err(said)?;
        settings.set_own(MODULE.id, &config)
    })
    .map_err(|error| match error.kind() {
        io::ErrorKind::InvalidData => error.to_string(),
        _ => format!("Shelf could not write {}: {error}", settings::FILE),
    })
}

/// The cards as lines of the settings file. `before` is the list the file has now.
fn lines(cards: &[Card], before: &[Entry], home: Option<&Path>) -> Vec<Entry> {
    let mut lines = Vec::new();
    for card in cards {
        let path = card.path.trim();
        if path.is_empty() {
            continue;
        }
        // A card keeps its name and keywords while it is a folder of folders, where Sift does not use them: a click
        // back on "This folder" finds them again.
        lines.push(Entry {
            path: path.to_owned(),
            inside: card.inside,
            name: card.name.trim().to_owned(),
            keywords: tidy(&card.keywords),
        });

        for found in &card.found {
            // Only a plain name: the folder is in the card's folder, nowhere else.
            let mut parts = Path::new(&found.name).components();
            if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
                continue;
            }
            let folder = Path::new(path).join(&found.name).display().to_string();
            // A name given to it by hand in the file is kept.
            let same = |entry: &&Entry| {
                !entry.inside && config::expand(entry.path.trim(), home) == config::expand(&folder, home)
            };
            let name = before
                .iter()
                .find(same)
                .map_or("", |entry| entry.name.trim())
                .to_owned();
            let keywords = tidy(&found.keywords);
            // A folder with nothing to say needs no line: the folder it is in gives it already.
            if !keywords.is_empty() || !name.is_empty() {
                lines.push(Entry {
                    path: folder,
                    inside: false,
                    name,
                    keywords,
                });
            }
        }
    }
    lines
}

/// Keywords as they are saved: no spaces around them, no empty one, and none twice whatever its case and accents.
fn tidy(keywords: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for word in keywords.iter().map(|word| word.trim()) {
        if !word.is_empty() && kept.iter().all(|other| order::fold(other) != order::fold(word)) {
            kept.push(word.to_owned());
        }
    }
    kept
}

/// The end of a path: the folder's own name.
pub(super) fn last(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Why a line of the list cannot be used, for its card.
fn why_not(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "Not there anymore.".to_owned(),
        io::ErrorKind::NotADirectory => "This is a file, not a folder. Ignored.".to_owned(),
        // What macOS answers when the person said no to its question about a protected folder.
        io::ErrorKind::PermissionDenied if cfg!(target_os = "macos") => {
            "Shelf does not have permission to look in it. Allow it in System Settings, under Privacy & Security."
                .to_owned()
        }
        io::ErrorKind::PermissionDenied => "Shelf does not have permission to look in it.".to_owned(),
        _ => format!("Shelf cannot look in it: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::scratch::Scratch;

    /// A home folder with a term of three courses and a folder elsewhere, and the app's data folder.
    struct Desk {
        scratch: Scratch,
        home: PathBuf,
        data: PathBuf,
        downloads: PathBuf,
    }

    impl Desk {
        fn new(test: &str, folders: &str) -> Self {
            let scratch = Scratch::new(test);
            let home = scratch.dir().join("home");
            for folder in [
                "School/Autumn/Chimie",
                "School/Autumn/English",
                "School/Autumn/Physique",
                "Taxes 2026",
                "Downloads",
            ] {
                fs::create_dir_all(home.join(folder)).unwrap();
            }
            let data = scratch.dir().join("data");
            fs::create_dir_all(&data).unwrap();
            let settings = format!(
                "{{ \"modules\": {{ \"shelf\": false }}, \"sift\": {{ \"since\": \"2026-11-26T23:50:12Z\", \"folders\": {folders} }} }}"
            );
            fs::write(data.join(settings::FILE), settings).unwrap();
            Self {
                downloads: home.join("Downloads"),
                scratch,
                home,
                data,
            }
        }

        fn at(&self) -> Where<'_> {
            Where {
                data: &self.data,
                home: Some(&self.home),
                downloads: &self.downloads,
            }
        }

        fn file(&self) -> String {
            fs::read_to_string(self.data.join(settings::FILE)).unwrap()
        }
    }

    fn saved(desk: &Desk) -> Config {
        config::read(&config::settings_in(&desk.data).unwrap()).unwrap()
    }

    const SCHOOL: &str = "{ \"path\": \"~/School/Autumn\", \"inside\": true }";

    #[test]
    fn keywords_for_a_folder_found_inside_another_are_a_line_of_their_own_and_show_under_its_button() {
        let desk = Desk::new("sift-setup-keywords", &format!("[{SCHOOL}]"));
        let mut page = read(&desk.at());
        assert_eq!(page.cards.len(), 1);
        let labels: Vec<&str> = page.cards[0].found.iter().map(|found| found.label.as_str()).collect();
        assert_eq!(labels, ["Chimie", "English", "Physique"]);

        // The person types two keywords under Physique. One is there twice.
        page.cards[0].found[2].keywords = vec![" phys ".into(), "labo".into(), "PHYS".into()];
        set_cards(&desk.at(), &page.cards).unwrap();

        let file = saved(&desk);
        assert_eq!(file.folders.len(), 2);
        assert_eq!(
            file.folders[1].path,
            Path::new("~/School/Autumn").join("Physique").display().to_string()
        );
        assert_eq!(file.folders[1].keywords, ["phys", "labo"]);
        // The rest of the file is as it was.
        assert_eq!(file.since, "2026-11-26T23:50:12Z");
        assert!(desk.file().contains("\"shelf\": false"), "{}", desk.file());

        // Read back, it is still one card and three buttons, with the keywords under Physique.
        let page = read(&desk.at());
        assert_eq!((page.cards.len(), page.cards[0].found.len()), (1, 3));
        assert_eq!(page.cards[0].found[2].keywords, ["phys", "labo"]);

        // Taking the keywords away takes the line away.
        let mut cards = page.cards;
        cards[0].found[2].keywords.clear();
        set_cards(&desk.at(), &cards).unwrap();
        assert_eq!(saved(&desk).folders.len(), 1);
    }

    #[test]
    fn a_folder_that_is_not_there_is_said_on_its_card() {
        let folders = format!(
            "[{{ \"path\": \"~/nowhere\" }}, {SCHOOL}, {{ \"path\": \"~/Taxes 2026\", \"name\": \"Taxes\", \"keywords\": [\"invoice\"] }}, \
             {{ \"path\": \"~/School/Autumn/Gone course\", \"keywords\": [\"old\"] }}]"
        );
        let desk = Desk::new("sift-setup-gone", &folders);

        let page = read(&desk.at());

        assert!(page.needs_a_look());
        // The keywords of a course that is gone have no button to show under: they are a card, which says so.
        let said: Vec<bool> = page.cards.iter().map(|card| card.problem.is_some()).collect();
        assert_eq!(said, [true, false, false, true]);
        assert!(page.cards[0].problem.as_ref().unwrap().starts_with("Not there anymore"));
        assert_eq!((page.cards[1].found.len(), page.cards[2].name.as_str()), (3, "Taxes"));

        // With the two taken off the list, nothing needs a look.
        set_cards(&desk.at(), &page.cards[1..3]).unwrap();
        assert!(!read(&desk.at()).needs_a_look());
    }

    #[test]
    fn a_folder_is_added_once_with_a_short_path_and_a_file_is_refused() {
        let desk = Desk::new("sift-setup-add", "[]");
        let taxes = desk.home.join("Taxes 2026");
        let file = desk.scratch.file("notes.txt", "x");

        add(&desk.at(), std::slice::from_ref(&taxes)).unwrap();
        assert_eq!(
            add(&desk.at(), std::slice::from_ref(&taxes)).unwrap_err(),
            "Taxes 2026 is already on the list."
        );
        assert_eq!(
            add(&desk.at(), std::slice::from_ref(&file)).unwrap_err(),
            "notes.txt is not a folder."
        );

        let page = read(&desk.at());
        assert_eq!(page.cards.len(), 1);
        assert!(page.cards[0].path.starts_with('~'), "{}", page.cards[0].path);
        assert!(!page.cards[0].inside);

        // The watched folder: Downloads until another is chosen, and a file is refused there too.
        assert_eq!((page.watched.name.as_str(), page.watched.chosen), ("Downloads", false));
        assert!(set_watched(&desk.at(), Some(&file)).is_err());
        set_watched(&desk.at(), Some(&taxes)).unwrap();
        let watched = read(&desk.at()).watched;
        assert_eq!(
            (watched.name.as_str(), watched.chosen, watched.problem),
            ("Taxes 2026", true, None)
        );
        set_watched(&desk.at(), None).unwrap();
        assert!(!read(&desk.at()).watched.chosen);
    }

    #[test]
    fn settings_that_cannot_be_read_are_said_and_never_written_over() {
        let desk = Desk::new("sift-setup-broken", "[]");
        let broken = "{ \"sift\": { \"school_folder\": \"/school\" } }";
        fs::write(desk.data.join(settings::FILE), broken).unwrap();

        let page = read(&desk.at());
        assert!(
            page.problem.as_ref().unwrap().contains("school_folder"),
            "{:?}",
            page.problem
        );
        assert!(page.needs_a_look());

        let refused = set_hide_days(&desk.at(), 90).unwrap_err();
        assert!(refused.contains("school_folder"), "{refused}");
        assert_eq!(desk.file(), broken);
    }
}
