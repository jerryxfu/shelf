//! The panel's theme: what is painted behind the interface, one choice for light mode and one for dark mode.
//!
//! ```json
//! "theme": {
//!   "dark": "system",
//!   "light": "system"
//! }
//! ```
//!
//! `system` is the system's own look. The other names are the page's (`src/panel/themes.scss`), and a name it does
//! not know counts as `system`: the core only carries the two names from the settings file to the page.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::settings::{self, Loaded, Settings};

/// The theme's key in the settings file, next to the modules' own.
pub const KEY: &str = "theme";

const SYSTEM: &str = "system";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// The theme when the system is in light mode.
    pub light: String,
    /// The theme when the system is in dark mode.
    pub dark: String,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            light: SYSTEM.to_owned(),
            dark: SYSTEM.to_owned(),
        }
    }
}

/// The theme the settings file in `dir` names, read now. Whatever is wrong with the file, the answer is `system`.
pub fn load(dir: &Path) -> Theme {
    match settings::load(dir) {
        Loaded::Found(settings) => settings.own(KEY).unwrap_or_default(),
        Loaded::Missing | Loaded::Unreadable(_) => Theme::default(),
    }
}

/// Writes the theme's two lines in the settings when they are missing, so that the file shows what there is to
/// set. Says whether anything was added.
pub fn list_missing(settings: &mut Settings) -> bool {
    !settings.has_own(KEY) && settings.set_own(KEY, &Theme::default()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn the_theme_is_read_from_the_settings_file_and_is_system_otherwise() {
        let scratch = Scratch::new("theme");
        assert_eq!(load(scratch.dir()), Theme::default());

        scratch.file(settings::FILE, "{ \"theme\": { \"light\": \"dawn\" } }");
        let theme = load(scratch.dir());
        assert_eq!((theme.light.as_str(), theme.dark.as_str()), ("dawn", "system"));

        // A value of the wrong kind, then a file that is not JSON.
        scratch.file(settings::FILE, "{ \"theme\": \"dawn\" }");
        assert_eq!(load(scratch.dir()), Theme::default());
        scratch.file(settings::FILE, "{ \"theme\": ");
        assert_eq!(load(scratch.dir()), Theme::default());
    }
}
