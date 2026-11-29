//! The files the person put aside. There are two steps, and neither touches the file itself.
//!
//! - **Skipped** means "later". The file stops being new and joins the older downloads.
//! - **Hidden** means "not for a while". The file is listed apart, at the very end, and comes back among the older
//!   downloads when its time has run out.
//!
//! The list is kept in a file of its own in the app's data folder, `sift-aside.json`, and not in the settings:
//! Shelf writes it at every click, and the settings file is for people to edit.
//!
//! ```json
//! [
//!   { "name": "scan_0042.pdf", "arrived": 1795737012 },
//!   { "name": "installer_4.2.dmg", "arrived": 1795650000, "hidden": 1795740000 }
//! ]
//! ```
//!
//! A file is known by its name and by the moment it arrived, so a later download with the same name is a new file.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use super::waiting::Waiting;

pub const FILE: &str = "sift-aside.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    name: String,
    /// When it arrived, in seconds since 1970. `None` when the system did not say.
    arrived: Option<u64>,
    /// When it was hidden, in seconds since 1970. Left out of the file for a file that is only skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden: Option<u64>,
}

impl Entry {
    fn is(&self, file: &Waiting) -> bool {
        self.name == file.name && self.arrived == seconds(file.arrived)
    }
}

#[derive(Debug)]
pub struct Aside {
    file: PathBuf,
    entries: Vec<Entry>,
}

impl Aside {
    /// The list kept in `dir`. No file, or one that cannot be read, gives an empty list: the worst that can happen
    /// is that files put aside show again.
    pub fn load(dir: &Path) -> Self {
        let file = dir.join(FILE);
        let entries = fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { file, entries }
    }

    /// Whether the file was put aside, skipped or hidden. Either way it is no longer a new file.
    pub fn contains(&self, file: &Waiting) -> bool {
        self.entry(file).is_some()
    }

    pub fn is_hidden(&self, file: &Waiting) -> bool {
        self.entry(file).is_some_and(|entry| entry.hidden.is_some())
    }

    /// Skips files: they join the older downloads. A file that is hidden stays hidden.
    pub fn skip<'a>(&mut self, files: impl IntoIterator<Item = &'a Waiting>) -> io::Result<()> {
        for file in files {
            self.entry_for(file);
        }
        self.save()
    }

    /// Takes a skip back: the file is as if it had never been put aside.
    pub fn unskip(&mut self, file: &Waiting) -> io::Result<()> {
        self.entries.retain(|entry| !entry.is(file));
        self.save()
    }

    /// Hides files, from `now`. A file that is hidden already keeps the moment it was hidden at.
    pub fn hide<'a>(&mut self, files: impl IntoIterator<Item = &'a Waiting>, now: SystemTime) -> io::Result<()> {
        let now = seconds(Some(now)).unwrap_or(0);
        for file in files {
            self.entry_for(file).hidden.get_or_insert(now);
        }
        self.save()
    }

    /// Shows hidden files again. They stay skipped: they come back among the older downloads, not as new files.
    pub fn show<'a>(&mut self, files: impl IntoIterator<Item = &'a Waiting>) -> io::Result<()> {
        for file in files {
            if let Some(entry) = self.entries.iter_mut().find(|entry| entry.is(file)) {
                entry.hidden = None;
            }
        }
        self.save()
    }

    /// Forgets every file put aside, and removes the list's file.
    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// How many files are only skipped, and how many are hidden.
    pub fn counts(&self) -> (usize, usize) {
        let hidden = self.entries.iter().filter(|entry| entry.hidden.is_some()).count();
        (self.entries.len() - hidden, hidden)
    }

    /// Brings the list up to date with what is in the folder at `now`. It is saved at the next click.
    ///
    /// - A file that left the folder is forgotten, which keeps the list from growing for ever.
    /// - A hidden file whose time has run out is shown again. `hide_for` is that time, and `None` means for good.
    /// - A skip that changes nothing is dropped. `matters` says whether it does: it does not for a file that
    ///   counts as an older download anyway.
    pub fn tidy(
        &mut self,
        present: &[Waiting],
        now: SystemTime,
        hide_for: Option<Duration>,
        matters: impl Fn(&Waiting) -> bool,
    ) {
        let now = seconds(Some(now)).unwrap_or(0);
        self.entries.retain_mut(|entry| {
            let Some(file) = present.iter().find(|file| entry.is(file)) else {
                return false;
            };
            if let (Some(hidden), Some(hide_for)) = (entry.hidden, hide_for)
                && hidden.saturating_add(hide_for.as_secs()) <= now
            {
                entry.hidden = None;
            }
            entry.hidden.is_some() || matters(file)
        });
    }

    fn entry(&self, file: &Waiting) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.is(file))
    }

    /// The file's entry, made now if it has none.
    fn entry_for(&mut self, file: &Waiting) -> &mut Entry {
        let at = self.entries.iter().position(|entry| entry.is(file)).unwrap_or_else(|| {
            self.entries.push(Entry {
                name: file.name.clone(),
                arrived: seconds(file.arrived),
                hidden: None,
            });
            self.entries.len() - 1
        });
        &mut self.entries[at]
    }

    fn save(&self) -> io::Result<()> {
        let mut text = serde_json::to_string_pretty(&self.entries)?;
        text.push('\n');
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&self.file, text)
    }
}

fn seconds(moment: Option<SystemTime>) -> Option<u64> {
    Some(moment?.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn file(name: &str, arrived: u64) -> Waiting {
        Waiting {
            path: PathBuf::from("/downloads").join(name),
            name: name.to_owned(),
            size: 1,
            arrived: Some(at(arrived)),
        }
    }

    #[test]
    fn a_file_put_aside_is_remembered_after_a_restart() {
        let scratch = Scratch::new("sift-aside");
        // A folder that is not there yet, as on the first start.
        let data = scratch.dir().join("data");
        let mut aside = Aside::load(&data);
        assert!(!aside.contains(&file("scan.pdf", 100)));

        aside.skip([&file("scan.pdf", 100)]).unwrap();
        aside.hide([&file("photo.png", 200)], at(5000)).unwrap();

        let read_back = Aside::load(&data);
        assert!(read_back.contains(&file("scan.pdf", 100)));
        assert!(!read_back.is_hidden(&file("scan.pdf", 100)));
        assert!(read_back.is_hidden(&file("photo.png", 200)));
        assert!(!read_back.contains(&file("other.pdf", 100)));
        // A skipped file has no "hidden" in the file at all.
        let text = fs::read_to_string(data.join(FILE)).unwrap();
        assert_eq!(text.matches("\"hidden\"").count(), 1, "{text}");
    }

    #[test]
    fn a_later_file_of_the_same_name_is_not_the_one_put_aside() {
        let scratch = Scratch::new("sift-aside-same-name");
        let mut aside = Aside::load(scratch.dir());

        aside.hide([&file("document.pdf", 100)], at(200)).unwrap();

        assert!(!aside.contains(&file("document.pdf", 5000)));
    }

    #[test]
    fn a_skip_can_be_taken_back_and_a_hidden_file_shown_again() {
        let scratch = Scratch::new("sift-aside-back");
        let mut aside = Aside::load(scratch.dir());
        let (scan, photo) = (file("scan.pdf", 100), file("photo.png", 200));
        aside.skip([&scan, &photo]).unwrap();

        aside.unskip(&scan).unwrap();
        assert!(!aside.contains(&scan));

        aside.hide([&photo], at(300)).unwrap();
        aside.show([&photo]).unwrap();
        // No longer hidden, but still put aside: it does not become a new file again.
        assert!(!aside.is_hidden(&photo));
        assert!(aside.contains(&photo));
    }

    #[test]
    fn a_hidden_file_comes_back_when_its_time_has_run_out() {
        let scratch = Scratch::new("sift-aside-runs-out");
        let mut aside = Aside::load(scratch.dir());
        let present = [file("installer.dmg", 100)];
        aside.hide(&present, at(1000)).unwrap();
        let month = Some(30 * DAY);

        aside.tidy(&present, at(1000) + 29 * DAY, month, |_| true);
        assert!(aside.is_hidden(&present[0]));

        aside.tidy(&present, at(1000) + 30 * DAY, month, |_| true);
        assert!(!aside.is_hidden(&present[0]));
        // It comes back as a skipped file, not as a new one.
        assert!(aside.contains(&present[0]));

        // Hidden for good: the time never runs out.
        aside.hide(&present, at(1000)).unwrap();
        aside.tidy(&present, at(1000) + 5000 * DAY, None, |_| true);
        assert!(aside.is_hidden(&present[0]));
    }

    #[test]
    fn files_that_left_and_skips_that_change_nothing_are_forgotten() {
        let scratch = Scratch::new("sift-aside-forget");
        let mut aside = Aside::load(scratch.dir());
        aside
            .skip([&file("gone.pdf", 1), &file("new.pdf", 500), &file("old.pdf", 2)])
            .unwrap();
        aside.hide([&file("old hidden.pdf", 3)], at(900)).unwrap();

        // `gone.pdf` was deleted by hand. Files that arrived before 100 are older downloads whatever the list says.
        let present = [file("new.pdf", 500), file("old.pdf", 2), file("old hidden.pdf", 3)];
        aside.tidy(&present, at(1000), None, |file| file.arrived >= Some(at(100)));

        let left: Vec<&str> = aside.entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(left, ["new.pdf", "old hidden.pdf"]);
    }

    #[test]
    fn a_list_that_cannot_be_read_is_an_empty_list() {
        let scratch = Scratch::new("sift-aside-broken");
        scratch.file(FILE, "[ { \"name\": ");

        let mut aside = Aside::load(scratch.dir());

        assert!(aside.entries.is_empty());
        // The next click writes a good file again.
        aside.skip([&file("a.pdf", 1)]).unwrap();
        assert!(Aside::load(scratch.dir()).contains(&file("a.pdf", 1)));
    }
}
