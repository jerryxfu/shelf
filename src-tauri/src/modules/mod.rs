//! The modules Shelf is built from, and which of them run.
//!
//! A module is one ability of the app: the shelf, Sift, a model to ask. Modules are built into the app. Each has its own folder here
//! and describes itself with a [`Module`], and [`ALL`] lists them.
//!
//! Plain Rust: nothing in this file knows about Tauri. Starting the modules that run is done in `lib.rs`.
//!
//! To add a module: make its folder with a `MODULE` in it, add that to [`ALL`], then start it and list its commands
//! in `lib.rs`. One with a view in the panel is also named in `commands.rs` and `panel.rs`, and gets its view in the
//! interface (`src/panel/Panel.tsx`).

use crate::settings::Settings;

pub mod ai;
pub mod shelf;
pub mod sift;

/// A system Shelf can run on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    MacOs,
    Windows,
    /// Any other system, such as Linux. Shelf is not made for these: no module lists it, so none runs there.
    Other,
}

impl System {
    /// The system this copy of Shelf was built for. `cfg!` is decided when the app is compiled, not while it runs.
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Other
        }
    }
}

/// What a module says about itself.
#[derive(Debug)]
pub struct Module {
    /// Its name in the settings file and in the action log. Once people use a module, its id must not change.
    pub id: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// What it does, in a few words, for the settings window.
    pub about: &'static str,
    /// The systems it works on.
    pub systems: &'static [System],
}

impl Module {
    pub fn supports(&self, system: System) -> bool {
        self.systems.contains(&system)
    }

    /// Whether the module runs: it must work on this system and be switched on in the settings. A module that does
    /// not run starts nothing.
    pub fn runs(&self, system: System, settings: &Settings) -> bool {
        self.supports(system) && settings.is_on(self.id)
    }
}

/// Every module, in the order the interface shows them.
pub const ALL: &[&Module] = &[&shelf::MODULE, &sift::MODULE, &ai::MODULE];

/// The settings of a new installation: every module is listed, and on.
pub fn default_settings() -> Settings {
    let mut settings = Settings::default();
    list_missing(&mut settings);
    settings
}

/// Lists the modules the settings do not mention yet, as on, which is what a module that is not mentioned is. That
/// gives a file that shows what there is to switch off. Says whether anything was added.
pub fn list_missing(settings: &mut Settings) -> bool {
    let mut added = false;
    for module in ALL {
        if !settings.modules.contains_key(module.id) {
            settings.modules.insert(module.id.to_owned(), true);
            added = true;
        }
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_modules_share_an_id() {
        for (index, module) in ALL.iter().enumerate() {
            assert!(
                ALL[..index].iter().all(|earlier| earlier.id != module.id),
                "two modules are called {}",
                module.id
            );
            // A module's own values are kept under its id, next to the `modules` key of the settings file.
            assert_ne!(module.id, "modules");
        }
    }

    #[test]
    fn a_module_supports_only_the_systems_it_lists() {
        let mac_only = Module {
            id: "mac-only",
            name: "Mac only",
            about: "Only there to test with",
            systems: &[System::MacOs],
        };

        assert!(mac_only.supports(System::MacOs));
        assert!(!mac_only.supports(System::Windows));
        assert!(!mac_only.supports(System::Other));
    }

    #[test]
    fn the_shelf_and_sift_are_for_macos_and_windows() {
        for module in [&shelf::MODULE, &sift::MODULE] {
            assert!(module.supports(System::MacOs));
            assert!(module.supports(System::Windows));
            assert!(!module.supports(System::Other));
        }
    }

    #[test]
    fn with_the_default_settings_every_module_is_listed_and_on() {
        let settings = default_settings();

        for module in ALL {
            assert_eq!(settings.modules.get(module.id), Some(&true));
        }
        assert!(shelf::MODULE.runs(System::MacOs, &settings));
        assert!(shelf::MODULE.runs(System::Windows, &settings));
    }

    #[test]
    fn a_module_added_since_the_file_was_written_is_listed_and_the_rest_is_kept() {
        // A file from before Sift, with the shelf switched off.
        let mut settings = Settings::default();
        settings.modules.insert(shelf::MODULE.id.to_owned(), false);

        assert!(list_missing(&mut settings));

        assert_eq!(settings.modules.get(shelf::MODULE.id), Some(&false));
        assert_eq!(settings.modules.get(sift::MODULE.id), Some(&true));
        // Nothing is missing any more.
        assert!(!list_missing(&mut settings));
    }

    #[test]
    fn a_module_switched_off_does_not_run() {
        let mut settings = default_settings();
        settings.modules.insert(shelf::MODULE.id.to_owned(), false);

        assert!(!shelf::MODULE.runs(System::MacOs, &settings));
    }

    #[test]
    fn a_module_does_not_run_on_a_system_it_does_not_support() {
        // On in the settings, but that is not enough.
        let settings = default_settings();

        assert!(!shelf::MODULE.runs(System::Other, &settings));
    }
}
