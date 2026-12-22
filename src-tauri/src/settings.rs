//! Shelf's settings: one JSON file in the app's data folder, laid out to be read and edited by hand.
//!
//! ```json
//! {
//!   "modules": {
//!     "shelf": true,
//!     "sift": true
//!   },
//!   "sift": {
//!     "watched_folder": "~/Inbox"
//!   },
//!   "theme": {
//!     "dark": "system",
//!     "light": "system"
//!   }
//! }
//! ```
//!
//! `modules` says which modules are on. Every other key is a part of Shelf, and what is under it belongs to that
//! part: a module's own values under the module's id, the panel's theme under `theme`. This file keeps them without
//! looking inside, so a module can add a value without anything changing here.
//!
//! Plain Rust: nothing here knows about Tauri. The caller says which folder the file is in.

use std::{collections::BTreeMap, fs, io, path::Path};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::whole;

pub const FILE: &str = "settings.json";

/// The name the settings file is kept under once the settings are reset.
pub const OLD: &str = "settings-old.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Which modules are on, by id. A `BTreeMap` keeps its keys in order, so the file lists the modules the same way
    /// every time it is written. An id that no module has is kept as it is.
    #[serde(default)]
    pub modules: BTreeMap<String, bool>,
    /// Each module's own values, under the module's id. `flatten` puts every other key of the file in here. A
    /// `Value` is any piece of JSON, kept as it is: only the module knows what it means.
    #[serde(flatten)]
    own: BTreeMap<String, Value>,
}

/// What reading the settings file gave.
#[derive(Debug, PartialEq)]
pub enum Loaded {
    Found(Settings),
    /// There is no file yet.
    Missing,
    /// There is a file, but it cannot be read or is not valid. The text says why. The file is left as it is: it may
    /// hold choices that only need a small fix by hand.
    Unreadable(String),
}

/// Reads the settings file in `dir`. It never changes anything on disk.
pub fn load(dir: &Path) -> Loaded {
    let text = match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
        Err(error) => return Loaded::Unreadable(error.to_string()),
    };
    // Some Windows editors put an invisible mark at the start of a file, which is not valid JSON.
    match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(settings) => Loaded::Found(settings),
        Err(error) => Loaded::Unreadable(error.to_string()),
    }
}

impl Settings {
    /// Whether a module is switched on. A module the file does not mention is on.
    pub fn is_on(&self, module: &str) -> bool {
        self.modules.get(module).copied().unwrap_or(true)
    }

    /// A module's own values, read as the type the module asks for. `T` stands for that type: the module says which
    /// values it has, and this file does not need to know. With nothing under the module's id, every value is the
    /// type's default.
    ///
    /// The error says what is wrong, as when a value is of the wrong kind.
    pub fn own<T: DeserializeOwned + Default>(&self, module: &str) -> Result<T, String> {
        match self.own.get(module) {
            Some(values) => T::deserialize(values).map_err(|error| error.to_string()),
            None => Ok(T::default()),
        }
    }

    /// The same, with an error to show the person as it is: it says which part of the file is wrong.
    pub fn own_or_why<T: DeserializeOwned + Default>(&self, module: &str) -> Result<T, String> {
        (self.own(module)).map_err(|problem| format!("The \"{module}\" part of {FILE} could not be read: {problem}."))
    }

    /// Whether the file has anything under this key.
    pub fn has_own(&self, key: &str) -> bool {
        self.own.contains_key(key)
    }

    /// Puts a module's own values in place of the ones it had. Nothing is written to disk: see [`update`].
    pub fn set_own<T: Serialize>(&mut self, module: &str, values: &T) -> io::Result<()> {
        self.own.insert(module.to_owned(), serde_json::to_value(values)?);
        Ok(())
    }

    /// Writes the settings file in `dir`, in place of the one that was there. The folder is made if needed.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        whole::write(&dir.join(FILE), self)
    }
}

/// Changes the settings file in `dir` while Shelf runs: reads it as it is now, lets `change` edit it, and writes it
/// back. Reading it again first keeps what was changed by hand since Shelf started.
///
/// Refuses when the file is there but cannot be read: writing over it would wipe choices that only need a small fix.
pub fn update(dir: &Path, change: impl FnOnce(&mut Settings) -> io::Result<()>) -> io::Result<()> {
    let mut settings = match load(dir) {
        Loaded::Found(settings) => settings,
        Loaded::Missing => Settings::default(),
        Loaded::Unreadable(problem) => return Err(io::Error::new(io::ErrorKind::InvalidData, problem)),
    };
    change(&mut settings)?;
    settings.save(dir)
}

/// The settings in `dir`, read now. No file yet is a file with nothing set. The error says in one line why the file
/// could not be read.
pub fn read(dir: &Path) -> Result<Settings, String> {
    match load(dir) {
        Loaded::Found(settings) => Ok(settings),
        Loaded::Missing => Ok(Settings::default()),
        Loaded::Unreadable(problem) => Err(format!("{FILE} could not be read: {problem}.")),
    }
}

/// Changes a module's own values in the settings file in `dir`, as [`update`] does. Refuses too when those values
/// cannot be read, or when `edit` does. The error is one plain line.
pub fn change_own<T: Serialize + DeserializeOwned + Default>(
    dir: &Path,
    module: &str,
    edit: impl FnOnce(&mut T) -> Result<(), String>,
) -> Result<(), String> {
    // `update` only knows system errors, so ours travels inside one. It reads the same either way.
    let said = |problem: String| io::Error::new(io::ErrorKind::InvalidData, problem);
    update(dir, |settings| {
        let mut values = settings.own_or_why(module).map_err(said)?;
        edit(&mut values).map_err(said)?;
        settings.set_own(module, &values)
    })
    .map_err(|error| match error.kind() {
        io::ErrorKind::InvalidData => error.to_string(),
        _ => format!("Shelf could not write {FILE}: {error}"),
    })
}

/// Resets the settings in `dir`: the file is kept under another name, [`OLD`], and Shelf goes on as with no file
/// at all. It works on a file that cannot be read too. A file kept by an earlier reset is replaced.
pub fn reset(dir: &Path) -> io::Result<()> {
    match fs::rename(dir.join(FILE), dir.join(OLD)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn a_reset_keeps_the_file_under_another_name_even_one_that_cannot_be_read() {
        let scratch = Scratch::new("settings-reset");
        scratch.file(FILE, "{ not json");

        reset(scratch.dir()).unwrap();

        assert_eq!(load(scratch.dir()), Loaded::Missing);
        assert_eq!(fs::read_to_string(scratch.dir().join(OLD)).unwrap(), "{ not json");
        // With no file there is nothing to reset, and the file kept stays.
        reset(scratch.dir()).unwrap();
        assert!(scratch.dir().join(OLD).exists());
    }

    #[test]
    fn with_no_file_nothing_is_found_and_every_module_is_on() {
        let scratch = Scratch::new("settings-missing");

        assert_eq!(load(scratch.dir()), Loaded::Missing);
        assert!(Settings::default().is_on("shelf"));
    }

    #[test]
    fn saved_settings_are_read_back() {
        let scratch = Scratch::new("settings-save");
        // A folder that is not there yet, as on the first start.
        let dir = scratch.dir().join("data");
        let mut settings = Settings::default();
        settings.modules.insert("shelf".into(), false);

        settings.save(&dir).unwrap();

        assert_eq!(load(&dir), Loaded::Found(settings.clone()));
        assert!(!settings.is_on("shelf"));
        // Laid out for a person: one module per line.
        let text = fs::read_to_string(dir.join(FILE)).unwrap();
        assert_eq!(text, "{\n  \"modules\": {\n    \"shelf\": false\n  }\n}\n");
        assert!(!dir.join(format!("{FILE}.tmp")).exists());
    }

    #[test]
    fn saving_again_replaces_the_file() {
        let scratch = Scratch::new("settings-replace");
        let mut settings = Settings::default();
        settings.modules.insert("shelf".into(), false);
        settings.save(scratch.dir()).unwrap();

        settings.modules.insert("shelf".into(), true);
        settings.save(scratch.dir()).unwrap();

        assert_eq!(load(scratch.dir()), Loaded::Found(settings));
    }

    #[test]
    fn a_file_that_is_not_valid_is_reported_and_left_as_it_is() {
        let scratch = Scratch::new("settings-invalid");
        // A slip of the hand, and a value of the wrong kind.
        for broken in [
            "{ \"modules\": { \"shelf\": fals } }",
            "{ \"modules\": { \"shelf\": \"no\" } }",
            "",
        ] {
            let file = scratch.file(FILE, broken);

            assert!(
                matches!(load(scratch.dir()), Loaded::Unreadable(_)),
                "read without a word: {broken:?}"
            );
            assert_eq!(fs::read_to_string(file).unwrap(), broken);
        }
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_reported() {
        let scratch = Scratch::new("settings-unreadable");
        // A folder where the file should be: it is there, but it cannot be read as a file.
        fs::create_dir(scratch.dir().join(FILE)).unwrap();

        assert!(matches!(load(scratch.dir()), Loaded::Unreadable(_)));
        assert!(scratch.dir().join(FILE).is_dir());
    }

    #[test]
    fn a_module_the_file_does_not_mention_is_on_and_an_unknown_one_is_kept() {
        let scratch = Scratch::new("settings-partial");
        scratch.file(FILE, "{ \"modules\": { \"from-a-newer-shelf\": false } }");

        let Loaded::Found(settings) = load(scratch.dir()) else {
            panic!("the file is valid");
        };

        assert!(settings.is_on("shelf"));
        assert_eq!(settings.modules.get("from-a-newer-shelf"), Some(&false));
    }

    #[test]
    fn an_empty_object_and_a_windows_mark_at_the_start_are_fine() {
        let scratch = Scratch::new("settings-lenient");

        scratch.file(FILE, "{}");
        assert_eq!(load(scratch.dir()), Loaded::Found(Settings::default()));

        scratch.file(FILE, "\u{feff}{ \"modules\": { \"shelf\": false } }");
        let Loaded::Found(settings) = load(scratch.dir()) else {
            panic!("the mark at the start is skipped");
        };
        assert!(!settings.is_on("shelf"));
    }

    /// A module's own values, as a module would declare them.
    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct Own {
        folder: String,
        count: u32,
    }

    #[test]
    fn a_module_reads_its_own_values_and_gets_defaults_for_what_is_missing() {
        let scratch = Scratch::new("settings-own");
        scratch.file(
            FILE,
            "{ \"modules\": { \"sift\": true }, \"sift\": { \"folder\": \"/school\" } }",
        );
        let Loaded::Found(settings) = load(scratch.dir()) else {
            panic!("the file is valid");
        };

        let own: Own = settings.own("sift").unwrap();

        assert_eq!(
            own,
            Own {
                folder: "/school".into(),
                count: 0
            }
        );
        // A module with nothing in the file gets its defaults.
        assert_eq!(settings.own::<Own>("shelf").unwrap(), Own::default());
        assert!(settings.is_on("sift"));
    }

    #[test]
    fn a_value_of_the_wrong_kind_is_reported_to_the_module_that_asks() {
        let scratch = Scratch::new("settings-own-wrong");
        scratch.file(FILE, "{ \"sift\": { \"folder\": 5 } }");
        let Loaded::Found(settings) = load(scratch.dir()) else {
            panic!("the file is valid JSON, so the core reads it");
        };

        let problem = settings.own::<Own>("sift").unwrap_err();

        assert!(problem.contains("expected a string"), "{problem}");
    }

    #[test]
    fn a_modules_own_values_are_saved_under_its_id_and_the_rest_is_kept() {
        let scratch = Scratch::new("settings-own-save");
        scratch.file(
            FILE,
            "{ \"modules\": { \"shelf\": false }, \"from-a-newer-shelf\": { \"a\": 1 } }",
        );

        update(scratch.dir(), |settings| {
            settings.set_own(
                "sift",
                &Own {
                    folder: "/school".into(),
                    count: 2,
                },
            )
        })
        .unwrap();

        let text = fs::read_to_string(scratch.dir().join(FILE)).unwrap();
        assert_eq!(
            text,
            "{\n  \"modules\": {\n    \"shelf\": false\n  },\n  \"from-a-newer-shelf\": {\n    \"a\": 1\n  },\n  \
             \"sift\": {\n    \"count\": 2,\n    \"folder\": \"/school\"\n  }\n}\n"
        );
    }

    #[test]
    fn update_keeps_what_was_changed_by_hand_and_makes_the_file_when_there_is_none() {
        let scratch = Scratch::new("settings-update");

        update(scratch.dir(), |settings| settings.set_own("sift", &Own::default())).unwrap();
        // Someone edits the file while Shelf runs.
        scratch.file(
            FILE,
            "{ \"modules\": { \"shelf\": false }, \"sift\": { \"folder\": \"/by-hand\" } }",
        );
        update(scratch.dir(), |settings| {
            let mut own: Own = settings.own("sift").unwrap();
            own.count = 7;
            settings.set_own("sift", &own)
        })
        .unwrap();

        let Loaded::Found(settings) = load(scratch.dir()) else {
            panic!("the file is valid");
        };
        assert!(!settings.is_on("shelf"));
        assert_eq!(
            settings.own::<Own>("sift").unwrap(),
            Own {
                folder: "/by-hand".into(),
                count: 7
            }
        );
    }

    #[test]
    fn update_refuses_to_write_over_a_file_that_cannot_be_read() {
        let scratch = Scratch::new("settings-update-broken");
        let file = scratch.file(FILE, "{ \"modules\": { \"shelf\": fals } }");

        let refused = update(scratch.dir(), |settings| settings.set_own("sift", &Own::default()));

        assert!(refused.is_err());
        assert_eq!(
            fs::read_to_string(file).unwrap(),
            "{ \"modules\": { \"shelf\": fals } }"
        );
    }
}
