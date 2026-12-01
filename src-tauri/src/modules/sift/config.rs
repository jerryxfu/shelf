//! Sift's own part of `settings.json`: where it looks, where it files, since when, and how long a hidden file stays
//! hidden.
//!
//! ```json
//! "sift": {
//!   "folders": [
//!     { "inside": true, "path": "~/School/Autumn" },
//!     { "keywords": ["invoice", "receipt"], "name": "Taxes", "path": "~/Documents/Taxes 2026" }
//!   ],
//!   "auto_move": false,
//!   "hide_days": 180,
//!   "notify": true,
//!   "since": "2026-11-26T23:50:12Z",
//!   "watched_folder": ""
//! }
//! ```
//!
//! The folders and the days are set in the settings window (`setup.rs`), or by hand. Sift writes `since` itself, once,
//! the first time it is switched on.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::MODULE;
use crate::settings::{self, Loaded, Settings};

/// What the settings file holds for Sift. An empty text means "not set".
///
/// `default` fills in what the file leaves out. `deny_unknown_fields` refuses a key Sift does not know, so that a
/// slip of the hand in a key's name is reported and not quietly ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Where Sift files, in the order the folders are offered.
    pub folders: Vec<Entry>,
    /// The folder new files arrive in. Empty means the system's Downloads folder.
    pub watched_folder: String,
    /// When Sift was first switched on, as `2026-11-26T23:50:12Z`. Files that arrived later are the new ones, and
    /// the ones from before are the older downloads.
    pub since: String,
    /// How many days a hidden file stays hidden. 0 means for good.
    pub hide_days: u32,
    /// Whether a notification says so when a new file has a guess.
    pub notify: bool,
    /// Whether Sift moves a new file by itself when its guess is sure. Off until the person switches it on. It only
    /// counts with `notify`: a notification says where the file went, with Undo.
    pub auto_move: bool,
}

/// One line of the list of folders: a folder to file into, or a folder whose folders are all filed into.
///
/// `skip_serializing_if` leaves a value out of the file when it says nothing, so that a line stays short.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Entry {
    /// The folder. `~/` at the start is the home folder.
    pub path: String,
    /// True: every folder inside `path` is offered, read from the disk each time. False: `path` itself is.
    #[serde(skip_serializing_if = "is_false")]
    pub inside: bool,
    /// The name on the folder's button. Empty means the folder's own name. Not used with `inside`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Words that name the folder: a file with one of them in its name is offered this folder first. Not used with
    /// `inside`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
}

/// `#[allow]` because serde hands the value over by reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !value
}

impl Default for Config {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            watched_folder: String::new(),
            since: String::new(),
            hide_days: 180,
            notify: true,
            auto_move: false,
        }
    }
}

/// The same, ready to use.
#[derive(Debug, Clone, PartialEq)]
pub struct Places {
    pub watched: PathBuf,
    /// Where Sift files, with the paths written out. Empty until some are set.
    pub folders: Vec<Source>,
    pub since: SystemTime,
    /// How long a hidden file stays hidden. `None` means for good.
    pub hide_for: Option<Duration>,
    /// Whether a notification says so when a new file has a guess.
    pub notify: bool,
    /// Whether a new file with a sure guess is moved without a click.
    pub auto_move: bool,
}

/// One line of the list of folders, with its path written out.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub path: PathBuf,
    /// Whether the folders inside `path` are the ones to file into, and not `path` itself.
    pub inside: bool,
    /// Empty means the folder's own name.
    pub name: String,
    pub keywords: Vec<String>,
}

/// Reads Sift's part of the settings. The error says in one line what is wrong with it.
///
/// The first time, there is no `since` yet. `now` becomes it, and it is saved in the settings file in `data`.
pub fn load(settings: &Settings, data: &Path, now: SystemTime) -> Result<(Config, SystemTime), String> {
    let mut config = read(settings)?;

    if config.since.is_empty() {
        config.since = text(now);
        // If this fails Sift still works: it only forgets the moment, and takes a new one at the next start.
        if let Err(error) = settings::update(data, |settings| settings.set_own(MODULE.id, &config)) {
            eprintln!("could not write Sift's settings in {}: {error}", data.display());
        }
    }
    let since = time(&config.since).ok_or_else(|| {
        format!(
            "\"since\" in {} is not a time like 2026-11-26T23:50:12Z: {}",
            settings::FILE,
            config.since
        )
    })?;
    Ok((config, since))
}

/// The settings file in `data`, read now. No file yet is a file with nothing set. The error says in one line why the
/// file could not be read.
pub fn settings_in(data: &Path) -> Result<Settings, String> {
    match settings::load(data) {
        Loaded::Found(settings) => Ok(settings),
        Loaded::Missing => Ok(Settings::default()),
        Loaded::Unreadable(problem) => Err(format!("{} could not be read: {problem}.", settings::FILE)),
    }
}

/// Sift's part of the settings, as the file has it. The error says in one line what is wrong with it.
pub fn read(settings: &Settings) -> Result<Config, String> {
    settings.own(MODULE.id).map_err(|problem| {
        format!(
            "The \"{}\" part of {} could not be read: {problem}.",
            MODULE.id,
            settings::FILE
        )
    })
}

impl Entry {
    /// The line with its path written out. `None` for a line with no path: it says nothing.
    pub fn source(&self, home: Option<&Path>) -> Option<Source> {
        let path = self.path.trim();
        (!path.is_empty()).then(|| Source {
            path: expand(path, home),
            inside: self.inside,
            name: self.name.trim().to_owned(),
            keywords: self.keywords.clone(),
        })
    }
}

impl Config {
    /// The folder new files arrive in: the one the settings name, or else `downloads`.
    pub fn watched(&self, home: Option<&Path>, downloads: &Path) -> PathBuf {
        match self.watched_folder.trim() {
            "" => downloads.to_path_buf(),
            folder => expand(folder, home),
        }
    }

    /// The folders as paths. `home` is the person's home folder, for a path written with `~`. `downloads` is the
    /// system's Downloads folder, watched unless the settings name another one.
    pub fn places(&self, since: SystemTime, home: Option<&Path>, downloads: &Path) -> Places {
        Places {
            watched: self.watched(home, downloads),
            // A line with no path is passed over.
            folders: self.folders.iter().filter_map(|entry| entry.source(home)).collect(),
            since,
            hide_for: (self.hide_days > 0).then(|| Duration::from_secs(u64::from(self.hide_days) * 24 * 60 * 60)),
            notify: self.notify,
            auto_move: self.auto_move,
        }
    }
}

/// A path as the settings file writes it: `~/School` is `School` in the home folder.
pub fn expand(path: &str, home: Option<&Path>) -> PathBuf {
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    match (rest, home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

/// The other way: a folder as the settings window writes it in the file, with `~` for the home folder. A path is
/// shorter that way, and reads the same on another machine.
pub fn written(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        _ => path.display().to_string(),
    }
}

/// A moment as the settings file writes it: `2026-11-26T23:50:12Z`, to the second, in universal time (UTC).
fn text(moment: SystemTime) -> String {
    let moment = OffsetDateTime::from(moment);
    let moment = moment.replace_nanosecond(0).unwrap_or(moment);
    moment.format(&Rfc3339).unwrap_or_default()
}

/// The moment a text of that form names. `None` when it is not of that form.
fn time(text: &str) -> Option<SystemTime> {
    OffsetDateTime::parse(text.trim(), &Rfc3339).ok().map(SystemTime::from)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::scratch::Scratch;

    /// 26 Nov 2026, 23:50:12 UTC.
    fn a_moment() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_795_737_012)
    }

    fn settings_in(scratch: &Scratch) -> Settings {
        super::settings_in(scratch.dir()).unwrap()
    }

    #[test]
    fn the_first_time_now_is_written_down_as_since() {
        let scratch = Scratch::new("sift-config-first");
        scratch.file(settings::FILE, "{ \"modules\": { \"shelf\": false } }");
        let now = a_moment() + Duration::from_millis(700);

        let (config, since) = load(&settings_in(&scratch), scratch.dir(), now).unwrap();

        assert_eq!(config.since, "2026-11-26T23:50:12Z");
        // To the second, as it will be read back at the next start.
        assert_eq!(since, a_moment());
        // Saved, with the folders there to fill in, and the rest of the file kept.
        let saved = settings_in(&scratch);
        assert_eq!(saved.own::<Config>(MODULE.id).unwrap(), config);
        assert!(!saved.is_on("shelf"));
        let text = std::fs::read_to_string(scratch.dir().join(settings::FILE)).unwrap();
        assert!(text.contains("\"folders\": []"), "{text}");
        assert!(text.contains("\"watched_folder\": \"\""), "{text}");
        assert!(text.contains("\"hide_days\": 180"), "{text}");
        assert!(text.contains("\"notify\": true"), "{text}");
    }

    #[test]
    fn after_the_first_time_since_is_read_and_nothing_is_written() {
        let scratch = Scratch::new("sift-config-later");
        let written = "{ \"sift\": { \"since\": \"2026-11-26T23:50:12Z\", \"folders\": [{ \"path\": \"/school\" }] } }";
        let file = scratch.file(settings::FILE, written);

        let (config, since) = load(
            &settings_in(&scratch),
            scratch.dir(),
            a_moment() + Duration::from_secs(900),
        )
        .unwrap();

        assert_eq!(since, a_moment());
        assert_eq!(config.folders[0].path, "/school");
        assert_eq!(std::fs::read_to_string(file).unwrap(), written);
    }

    #[test]
    fn a_time_written_by_hand_with_an_offset_is_understood() {
        // The same moment, as someone in Montreal would write it.
        assert_eq!(time("2026-11-26T18:50:12-05:00"), Some(a_moment()));
        assert_eq!(time(" 2026-11-26T23:50:12Z "), Some(a_moment()));
        assert_eq!(time("yesterday"), None);
    }

    #[test]
    fn what_is_wrong_is_said_in_one_line_and_nothing_is_written() {
        let scratch = Scratch::new("sift-config-wrong");
        for (wrong, expected) in [
            // A slip in a key's name.
            ("{ \"sift\": { \"folder\": [] } }", "unknown field `folder`"),
            (
                "{ \"sift\": { \"folders\": [{ \"path\": \"/school\", \"keyword\": [] }] } }",
                "unknown field `keyword`",
            ),
            // A value of the wrong kind.
            ("{ \"sift\": { \"folders\": \"/school\" } }", "expected a sequence"),
            ("{ \"sift\": { \"since\": \"yesterday\" } }", "is not a time like"),
        ] {
            let file = scratch.file(settings::FILE, wrong);

            let problem = load(&settings_in(&scratch), scratch.dir(), a_moment()).unwrap_err();

            assert!(problem.contains(expected), "{problem}");
            assert!(problem.contains("settings.json"), "{problem}");
            assert_eq!(std::fs::read_to_string(file).unwrap(), wrong);
        }
    }

    #[test]
    fn the_folders_are_written_out_and_the_watched_one_is_downloads_unless_another_is_named() {
        let home = Path::new("/home/sam");
        let downloads = PathBuf::from("/home/sam/Downloads");

        let unset = Config::default().places(a_moment(), Some(home), &downloads);
        assert_eq!(unset.watched, downloads);
        assert!(unset.folders.is_empty());
        assert_eq!(unset.since, a_moment());
        assert_eq!(unset.hide_for, Some(Duration::from_secs(180 * 24 * 60 * 60)));

        let set = Config {
            folders: vec![
                Entry {
                    path: " ~/School/Autumn ".into(),
                    inside: true,
                    ..Entry::default()
                },
                // A line left empty.
                Entry::default(),
                Entry {
                    path: "/elsewhere/Taxes 2026".into(),
                    name: " Taxes ".into(),
                    keywords: vec!["invoice".into()],
                    ..Entry::default()
                },
            ],
            watched_folder: "/elsewhere/Inbox".into(),
            hide_days: 0,
            ..Config::default()
        }
        .places(a_moment(), Some(home), &downloads);
        assert_eq!(set.watched, Path::new("/elsewhere/Inbox"));
        assert_eq!(
            set.folders,
            [
                Source {
                    path: "/home/sam/School/Autumn".into(),
                    inside: true,
                    name: String::new(),
                    keywords: vec![],
                },
                Source {
                    path: "/elsewhere/Taxes 2026".into(),
                    inside: false,
                    name: "Taxes".into(),
                    keywords: vec!["invoice".into()],
                },
            ]
        );
        // 0 days: hidden for good.
        assert_eq!(set.hide_for, None);
    }

    #[test]
    fn only_a_tilde_at_the_start_means_the_home_folder() {
        let home = Path::new("/home/sam");

        assert_eq!(expand("~/School", Some(home)), Path::new("/home/sam/School"));
        assert_eq!(expand("/a/~/b", Some(home)), Path::new("/a/~/b"));
        assert_eq!(expand("~other/School", Some(home)), Path::new("~other/School"));
        // With no home folder known, the path is left as written.
        assert_eq!(expand("~/School", None), Path::new("~/School"));

        // And back, as the settings window writes a folder that was picked.
        assert_eq!(
            expand(&written(Path::new("/home/sam/School/Autumn"), Some(home)), Some(home)),
            Path::new("/home/sam/School/Autumn")
        );
        assert!(written(Path::new("/home/sam/School"), Some(home)).starts_with('~'));
        assert_eq!(written(Path::new("/elsewhere/Taxes"), Some(home)), "/elsewhere/Taxes");
    }
}
