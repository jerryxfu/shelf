//! The AI module's own part of `settings.json`: where the model server is, which model to ask, and who may ask.
//!
//! ```json
//! "ai": {
//!   "model": "",
//!   "server": "http://localhost:1234",
//!   "sift": true
//! }
//! ```
//!
//! All three are set on the AI page of the settings window (`setup.rs`), or by hand.

use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use super::MODULE;
use crate::settings::{self, Loaded, Settings};

/// Where LM Studio's server listens unless told otherwise.
pub const DEFAULT_SERVER: &str = "http://localhost:1234";

/// What the settings file holds for the AI module.
///
/// `default` fills in what the file leaves out. `deny_unknown_fields` refuses a key the module does not know, so that
/// a slip of the hand in a key's name is reported and not quietly ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// The model server's address. It must be plain `http://`.
    pub server: String,
    /// The model's name on that server. Empty: the model that is loaded, or else the first on the server's list.
    pub model: String,
    /// Whether Sift asks the model for a folder when a file's name gives none.
    pub sift: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: DEFAULT_SERVER.to_owned(),
            model: String::new(),
            sift: true,
        }
    }
}

/// The module's part of the settings file in `data`, read now. No file yet is a file with nothing set. The error
/// says in one line why it could not be read.
pub fn load(data: &Path) -> Result<Config, String> {
    let settings = match settings::load(data) {
        Loaded::Found(settings) => settings,
        Loaded::Missing => Settings::default(),
        Loaded::Unreadable(problem) => return Err(format!("{} could not be read: {problem}.", settings::FILE)),
    };
    read(&settings)
}

fn read(settings: &Settings) -> Result<Config, String> {
    settings.own(MODULE.id).map_err(|problem| {
        format!(
            "The \"{}\" part of {} could not be read: {problem}.",
            MODULE.id,
            settings::FILE
        )
    })
}

/// Changes the module's part of the settings file. The file is read again first, so that what was changed elsewhere
/// since is kept. Refuses when the file, or this part of it, cannot be read: writing over it would wipe it.
pub fn change(data: &Path, edit: impl FnOnce(&mut Config)) -> Result<(), String> {
    // `settings::update` only knows system errors, so ours travels inside one. It reads the same either way.
    let said = |problem: String| io::Error::new(io::ErrorKind::InvalidData, problem);
    settings::update(data, |settings| {
        let mut config = read(settings).map_err(said)?;
        edit(&mut config);
        settings.set_own(MODULE.id, &config)
    })
    .map_err(|error| match error.kind() {
        io::ErrorKind::InvalidData => error.to_string(),
        _ => format!("Shelf could not write {}: {error}", settings::FILE),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn with_nothing_set_the_server_is_lm_studio_s_and_a_change_keeps_the_rest_of_the_file() {
        let scratch = Scratch::new("ai-config");
        scratch.file(
            settings::FILE,
            "{ \"modules\": { \"sift\": false }, \"ai\": { \"sift\": false } }",
        );

        let config = load(scratch.dir()).unwrap();
        assert_eq!(config.server, "http://localhost:1234");
        assert_eq!((config.model.as_str(), config.sift), ("", false));

        change(scratch.dir(), |config| config.model = "small-one".to_owned()).unwrap();

        let config = load(scratch.dir()).unwrap();
        assert_eq!((config.model.as_str(), config.sift), ("small-one", false));
        let Loaded::Found(settings) = settings::load(scratch.dir()) else {
            panic!("the file is gone");
        };
        assert!(!settings.is_on("sift"));
    }

    #[test]
    fn a_key_the_module_does_not_know_is_said_and_nothing_is_written_over_it() {
        let scratch = Scratch::new("ai-config-slip");
        let file = scratch.file(settings::FILE, "{ \"ai\": { \"modle\": \"small-one\" } }");

        assert!(load(scratch.dir()).unwrap_err().contains("modle"));
        assert!(change(scratch.dir(), |config| config.sift = false).is_err());
        assert!(std::fs::read_to_string(file).unwrap().contains("modle"));
    }
}
