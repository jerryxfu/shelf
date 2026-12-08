//! The shelf itself: the files kept until the user takes them off, and the groups some of them sit in.
//!
//! Plain Rust. Nothing here knows about windows, the tray or Tauri, so the interface can change without touching it.
//! The shelf keeps paths, never file contents, and it never changes anything on disk but its own list.
//!
//! A row is a file. It sits in a group, or in none: those are the plain shelf, where a dropped file lands. A file
//! is on the shelf once, in one place.
//!
//! The list is kept in a file of its own in the app's data folder, `shelf.json`, so that everything is still there
//! after Shelf quits. Only the paths are written, in the order of the rows, and for each group its name and whether
//! it is folded. The rest is read from the disk again. A file with `"rows"` alone, as Shelf wrote before it had
//! groups, is a shelf with no group.
//!
//! ```json
//! {
//!   "rows": [
//!     { "path": "/Users/sam/Desktop/budget.xlsx" }
//!   ],
//!   "groups": [
//!     {
//!       "name": "English",
//!       "folded": false,
//!       "rows": [
//!         { "path": "/Users/sam/School/English/Macbeth - act 3.pptx" }
//!       ]
//!     }
//!   ]
//! }
//! ```

use std::{
    fs, io, iter,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

pub const FILE: &str = "shelf.json";

/// The name a list that cannot be read is kept under, so that the next save does not write over it.
pub const OLD: &str = "shelf-old.json";

/// The name of a group made from one row, until another is typed.
const NEW_GROUP: &str = "New group";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    /// Size in bytes. `None` for a folder: adding up a folder's contents can be slow, and nothing needs it yet.
    pub size: Option<u64>,
    pub is_dir: bool,
    /// Whether the file was not there at the last look: moved, renamed, deleted, or on a disk that is unplugged.
    /// The row stays, since the file may come back.
    pub missing: bool,
}

/// Rows under a name. A group with no row left stays, until it is removed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: u64,
    pub name: String,
    /// Whether its rows are folded away. Kept here and in the file, not in the page: the page goes each time the
    /// panel is hidden.
    pub folded: bool,
    pub items: Vec<ShelfItem>,
}

/// The whole shelf, as the interface draws it: the rows with no group, then the groups.
#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub items: Vec<ShelfItem>,
    pub groups: Vec<Group>,
}

/// What the file holds. `default` gives an empty list for a part the file does not have.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    rows: Vec<Row>,
    #[serde(default)]
    groups: Vec<KeptGroup>,
}

/// One row as the file keeps it.
#[derive(Debug, Serialize, Deserialize)]
struct Row {
    path: PathBuf,
}

/// One group as the file keeps it.
#[derive(Debug, Serialize, Deserialize)]
struct KeptGroup {
    name: String,
    #[serde(default)]
    folded: bool,
    #[serde(default)]
    rows: Vec<Row>,
}

#[derive(Debug)]
pub struct Shelf {
    file: PathBuf,
    /// The rows with no group.
    items: Vec<ShelfItem>,
    groups: Vec<Group>,
    /// Rows and groups take their ids from the same count, so an id names one thing.
    next_id: u64,
    /// The group removed last, with its place among the groups: what Undo puts back. It is not written to the
    /// file, so it is gone when Shelf quits.
    removed: Option<(usize, Group)>,
}

impl Shelf {
    /// The shelf kept in `dir`, with its rows and groups in the order they were in. No file gives an empty shelf.
    ///
    /// A file that cannot be read gives an empty shelf too, but the file is first kept as `shelf-old.json`: the
    /// next save would write over it, and the list would be lost for good.
    pub fn load(dir: &Path) -> Self {
        let file = dir.join(FILE);
        let kept = match read(&file) {
            Ok(kept) => kept,
            Err(error) => {
                eprintln!(
                    "could not read {FILE} in {}, so the shelf starts empty and the file is kept as {OLD}: {error}",
                    dir.display()
                );
                if let Err(error) = fs::rename(&file, dir.join(OLD)) {
                    eprintln!("could not keep {FILE} as {OLD}: {error}");
                }
                Kept::default()
            }
        };

        let mut shelf = Self {
            file,
            items: Vec::new(),
            groups: Vec::new(),
            next_id: 0,
            removed: None,
        };
        for row in kept.rows {
            if let Some(item) = shelf.row(&row.path, Details::read(&row.path)) {
                shelf.items.push(item);
            }
        }
        for group in kept.groups {
            // The group goes on the shelf before its rows, so that a path written twice in it is seen.
            let at = shelf.new_group(group.name.trim(), shelf.groups.len());
            shelf.groups[at].folded = group.folded;
            for row in group.rows {
                if let Some(item) = shelf.row(&row.path, Details::read(&row.path)) {
                    shelf.groups[at].items.push(item);
                }
            }
        }
        shelf
    }

    /// The whole shelf, copied for the interface.
    pub fn listing(&self) -> Listing {
        Listing {
            items: self.items.clone(),
            groups: self.groups.clone(),
        }
    }

    /// How many rows are on the shelf, in a group or not.
    pub fn count(&self) -> usize {
        self.all().count()
    }

    /// The path of the row with this id, if it is on the shelf, in a group or not.
    pub fn path_of(&self, id: u64) -> Option<&Path> {
        let item = self.all().find(|item| item.id == id)?;
        Some(&item.path)
    }

    /// The paths of a group's rows, in order, if the group is on the shelf.
    pub fn paths_in(&self, group: u64) -> Option<Vec<PathBuf>> {
        let group = self.groups.iter().find(|other| other.id == group)?;
        Some(group.items.iter().map(|item| item.path.clone()).collect())
    }

    /// Puts files on the shelf, with no group, in the order given. A path that is already on the shelf, in a group
    /// or not, or that cannot be read, is skipped.
    pub fn add<P: AsRef<Path>>(&mut self, paths: impl IntoIterator<Item = P>) {
        let before = self.items.len();
        for path in paths {
            let path = path.as_ref();
            if let Some(details) = Details::read(path)
                && let Some(item) = self.row(path, Some(details))
            {
                self.items.push(item);
            }
        }
        if self.items.len() != before {
            self.save();
        }
    }

    /// Puts files in a group, at its end, in the order given: what a drop on the group's card does. A file that is
    /// on the shelf already moves there, unless it is in this very group: it then stays at its place. The group
    /// stays folded if it was. With a group that is not there, the files land with no group, as with [`Shelf::add`].
    pub fn add_to_group<P: AsRef<Path>>(&mut self, paths: impl IntoIterator<Item = P>, group: u64) {
        let Some(at) = self.groups.iter().position(|other| other.id == group) else {
            return self.add(paths);
        };
        let mut changed = false;
        for path in paths {
            let path = path.as_ref();
            if self.groups[at].items.iter().any(|item| item.path == path) {
                continue;
            }
            // The row it has on the shelf, taken out of where it is, or a new one.
            let on_shelf = self.all().find(|item| item.path == path).map(|item| item.id);
            let item = match on_shelf {
                Some(id) => self.take(id),
                None => Details::read(path).and_then(|details| self.row(path, Some(details))),
            };
            if let Some(item) = item {
                self.groups[at].items.push(item);
                changed = true;
            }
        }
        if changed {
            self.save();
        }
    }

    /// Takes a row off the shelf, in a group or not. The file itself is left alone.
    pub fn remove(&mut self, id: u64) {
        if self.take(id).is_some() {
            self.save();
        }
    }

    /// Reads every file's details again. A row whose file is gone stays, marked as missing, and is as before once
    /// the file is back.
    pub fn refresh(&mut self) {
        let in_groups = self.groups.iter_mut().flat_map(|group| group.items.iter_mut());
        for item in self.items.iter_mut().chain(in_groups) {
            match Details::read(&item.path) {
                Some(details) => {
                    item.size = details.size;
                    item.is_dir = details.is_dir;
                    item.missing = false;
                }
                None => item.missing = true,
            }
        }
    }

    /// Makes a group of the rows with no group, under `name`. It goes first among the groups: right where its rows
    /// were. Nothing happens with an empty name, or with no such row.
    pub fn keep_as_group(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.items.is_empty() {
            return;
        }
        let at = self.new_group(name, 0);
        // `take` leaves an empty list behind and hands over what was in it.
        self.groups[at].items = std::mem::take(&mut self.items);
        self.save();
    }

    /// Moves a row to the end of a group, or with `None` to the end of the rows with no group. The group it goes
    /// to is unfolded, so that the row stays in sight. Nothing happens if the row or the group is not there.
    pub fn move_row(&mut self, id: u64, group: Option<u64>) {
        // Looked for before the row is taken out: a row with nowhere to go must stay where it is.
        if let Some(group) = group
            && !self.groups.iter().any(|other| other.id == group)
        {
            return;
        }
        let Some(item) = self.take(id) else {
            return;
        };
        match group.and_then(|group| self.groups.iter_mut().find(|other| other.id == group)) {
            Some(group) => {
                group.items.push(item);
                group.folded = false;
            }
            None => self.items.push(item),
        }
        self.save();
    }

    /// Makes a group of one row, first among the groups, and gives the group's id. Its name is "New group" until
    /// another is given. `None` if the row is not on the shelf.
    pub fn move_to_new_group(&mut self, id: u64) -> Option<u64> {
        let item = self.take(id)?;
        let at = self.new_group(NEW_GROUP, 0);
        self.groups[at].items.push(item);
        self.save();
        Some(self.groups[at].id)
    }

    /// Gives a group another name. An empty name changes nothing.
    pub fn rename_group(&mut self, id: u64, name: &str) {
        let name = name.trim();
        let Some(group) = self.groups.iter_mut().find(|group| group.id == id) else {
            return;
        };
        if !name.is_empty() && group.name != name {
            group.name = name.to_owned();
            self.save();
        }
    }

    /// Folds a group's rows away, or shows them again.
    pub fn fold_group(&mut self, id: u64, folded: bool) {
        let Some(group) = self.groups.iter_mut().find(|group| group.id == id) else {
            return;
        };
        if group.folded != folded {
            group.folded = folded;
            self.save();
        }
    }

    /// Takes a group and its rows off the shelf. The files are left alone. The group is kept aside for
    /// [`Shelf::restore_group`], until another group is removed or Shelf quits.
    pub fn remove_group(&mut self, id: u64) {
        let Some(at) = self.groups.iter().position(|group| group.id == id) else {
            return;
        };
        self.removed = Some((at, self.groups.remove(at)));
        self.save();
    }

    /// Undoes [`Shelf::remove_group`]: puts the group removed last back at its place, if it is the one with this
    /// id. A row whose file was put on the shelf again in between is left out: a file is on the shelf once.
    pub fn restore_group(&mut self, id: u64) {
        if !self.removed.as_ref().is_some_and(|(_, group)| group.id == id) {
            return;
        }
        let Some((at, mut group)) = self.removed.take() else {
            return;
        };
        group.items.retain(|item| !self.has(&item.path));
        // Its place, or the end if groups were removed since.
        self.groups.insert(at.min(self.groups.len()), group);
        self.save();
    }

    /// Every row, in a group or not.
    fn all(&self) -> impl Iterator<Item = &ShelfItem> {
        let in_groups = self.groups.iter().flat_map(|group| group.items.iter());
        self.items.iter().chain(in_groups)
    }

    /// Whether this path is on the shelf, in a group or not.
    fn has(&self, path: &Path) -> bool {
        self.all().any(|item| item.path == path)
    }

    /// Takes a row out of the list it is in, and hands it over. `None` if it is not on the shelf.
    fn take(&mut self, id: u64) -> Option<ShelfItem> {
        let in_groups = self.groups.iter_mut().map(|group| &mut group.items);
        for list in iter::once(&mut self.items).chain(in_groups) {
            if let Some(at) = list.iter().position(|item| item.id == id) {
                return Some(list.remove(at));
            }
        }
        None
    }

    /// Puts an empty group at place `at` among the groups, and gives that place back. A name that is empty, which
    /// only a file written by hand can have, becomes "New group".
    fn new_group(&mut self, name: &str, at: usize) -> usize {
        self.next_id += 1;
        let group = Group {
            id: self.next_id,
            name: if name.is_empty() { NEW_GROUP } else { name }.to_owned(),
            folded: false,
            items: Vec::new(),
        };
        self.groups.insert(at, group);
        at
    }

    /// A new row for this path, to put in a list. `None` if the path is on the shelf already or its name cannot
    /// be shown. `details` is what the disk says about the file, or `None` when it is not there.
    fn row(&mut self, path: &Path, details: Option<Details>) -> Option<ShelfItem> {
        if self.has(path) {
            return None;
        }
        // The interface could not show, or hand back, a name or a path that is not valid Unicode.
        let (Some(_), Some(name)) = (path.to_str(), path.file_name().and_then(|name| name.to_str())) else {
            return None;
        };
        self.next_id += 1;
        Some(ShelfItem {
            id: self.next_id,
            path: path.to_path_buf(),
            name: name.to_owned(),
            size: details.as_ref().and_then(|details| details.size),
            is_dir: details.as_ref().is_some_and(|details| details.is_dir),
            missing: details.is_none(),
        })
    }

    /// Writes the list to its file. If that fails the shelf goes on as it is, for this run: the rows are still
    /// there to use, and the next change tries again.
    fn save(&self) {
        if let Err(error) = self.write() {
            eprintln!("could not write {}: {error}", self.file.display());
        }
    }

    fn write(&self) -> io::Result<()> {
        let rows = |items: &[ShelfItem]| -> Vec<Row> {
            let paths = items.iter().map(|item| item.path.clone());
            paths.map(|path| Row { path }).collect()
        };
        let kept = Kept {
            rows: rows(&self.items),
            groups: (self.groups.iter())
                .map(|group| KeptGroup {
                    name: group.name.clone(),
                    folded: group.folded,
                    rows: rows(&group.items),
                })
                .collect(),
        };
        let mut text = serde_json::to_string_pretty(&kept)?;
        text.push('\n');

        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        // Written under another name first, then renamed, as the settings are: the file is always whole, even if
        // Shelf stops halfway through writing.
        let unfinished = self.file.with_extension("json.tmp");
        fs::write(&unfinished, text)?;
        fs::rename(unfinished, &self.file)
    }
}

/// How many rows the list kept in `dir` has, in a group or not, and how many groups. Only the list is read, not
/// the files it names.
pub fn kept(dir: &Path) -> (usize, usize) {
    let Ok(kept) = read(&dir.join(FILE)) else {
        return (0, 0);
    };
    let in_groups: usize = kept.groups.iter().map(|group| group.rows.len()).sum();
    (kept.rows.len() + in_groups, kept.groups.len())
}

/// What a file holds. A file that is not there holds nothing.
fn read(file: &Path) -> io::Result<Kept> {
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Kept::default()),
        Err(error) => return Err(error),
    };
    Ok(serde_json::from_str(&text)?)
}

struct Details {
    size: Option<u64>,
    is_dir: bool,
}

impl Details {
    /// `None` when the file does not exist or cannot be read.
    fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        let is_dir = metadata.is_dir();
        Some(Self {
            size: (!is_dir).then_some(metadata.len()),
            is_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// Where a test's shelf keeps its list: a folder that is not there yet, as on the first start.
    fn data(scratch: &Scratch) -> PathBuf {
        scratch.dir().join("data")
    }

    fn names(shelf: &Shelf) -> Vec<&str> {
        shelf.items.iter().map(|item| item.name.as_str()).collect()
    }

    #[test]
    fn adds_files_and_folders_with_their_details() {
        let scratch = Scratch::new("details");
        let file = scratch.file("notes.txt", "hello");
        let mut shelf = Shelf::load(&data(&scratch));

        shelf.add([file.as_path(), scratch.dir()]);

        let items = &shelf.items;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "notes.txt");
        assert_eq!(items[0].size, Some(5));
        assert!(!items[0].is_dir);
        assert!(items[1].is_dir);
        assert_eq!(items[1].size, None);
    }

    #[test]
    fn skips_a_path_already_on_the_shelf_and_one_that_does_not_exist() {
        let scratch = Scratch::new("skips");
        let file = scratch.file("a.txt", "a");
        let mut shelf = Shelf::load(&data(&scratch));

        shelf.add([&file]);
        shelf.add([file.clone(), scratch.dir().join("missing.txt")]);

        assert_eq!(shelf.items.len(), 1);
    }

    #[test]
    fn removing_an_item_leaves_the_file_on_disk() {
        let scratch = Scratch::new("remove");
        let file = scratch.file("keep.txt", "still here");
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add([&file]);

        shelf.remove(shelf.items[0].id);

        assert!(shelf.items.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "still here");
    }

    #[test]
    fn the_rows_are_still_there_after_a_restart_in_their_order() {
        let scratch = Scratch::new("shelf-restart");
        let files = ["b.txt", "a.txt", "c.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add(&files);
        shelf.remove(shelf.items[1].id);

        let read_back = Shelf::load(&data(&scratch));

        assert_eq!(names(&read_back), ["b.txt", "c.txt"]);
        assert_eq!(kept(&data(&scratch)), (2, 0));
    }

    #[test]
    fn a_row_whose_file_is_gone_stays_and_is_as_before_when_the_file_is_back() {
        let scratch = Scratch::new("shelf-gone");
        let gone = scratch.file("gone.txt", "x");
        let grown = scratch.file("grown.txt", "x");
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add([&gone, &grown]);

        std::fs::remove_file(&gone).unwrap();
        std::fs::write(&grown, "longer").unwrap();
        shelf.refresh();

        assert_eq!(names(&shelf), ["gone.txt", "grown.txt"]);
        assert!(shelf.items[0].missing);
        assert_eq!(shelf.items[1].size, Some(6));

        // It stays over a restart too, still missing.
        let mut read_back = Shelf::load(&data(&scratch));
        assert_eq!(names(&read_back), ["gone.txt", "grown.txt"]);
        assert!(read_back.items[0].missing);

        std::fs::write(&gone, "back").unwrap();
        read_back.refresh();
        assert!(!read_back.items[0].missing);
        assert_eq!(read_back.items[0].size, Some(4));
    }

    #[test]
    fn a_list_that_cannot_be_read_is_kept_under_another_name() {
        let scratch = Scratch::new("shelf-broken");
        let broken = "{ \"rows\": [ { \"path\": ";
        scratch.file(FILE, broken);
        let file = scratch.file("a.txt", "a");

        let mut shelf = Shelf::load(scratch.dir());
        assert!(shelf.items.is_empty());
        // The next change writes a good file, and what was there is not lost.
        shelf.add([&file]);

        assert_eq!(names(&Shelf::load(scratch.dir())), ["a.txt"]);
        assert_eq!(fs::read_to_string(scratch.dir().join(OLD)).unwrap(), broken);
    }

    /// The names of a group's rows.
    fn rows_of(group: &Group) -> Vec<&str> {
        group.items.iter().map(|item| item.name.as_str()).collect()
    }

    /// Each group as its name, whether it is folded, and its rows.
    fn groups_of(shelf: &Shelf) -> Vec<(&str, bool, Vec<&str>)> {
        let groups = shelf.groups.iter();
        groups
            .map(|group| (group.name.as_str(), group.folded, rows_of(group)))
            .collect()
    }

    #[test]
    fn groups_are_still_there_after_a_restart_with_their_order_names_and_fold() {
        let scratch = Scratch::new("shelf-groups");
        let files = ["a.txt", "b.txt", "c.txt", "d.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add(&files[..2]);
        shelf.keep_as_group("English");
        shelf.add(&files[2..]);
        // An empty name makes no group. The next one goes first.
        shelf.keep_as_group("  ");
        shelf.keep_as_group(" Physique ");
        shelf.fold_group(shelf.groups[1].id, true);
        shelf.rename_group(shelf.groups[1].id, "Anglais");
        shelf.rename_group(shelf.groups[0].id, "");

        let read_back = Shelf::load(&data(&scratch));

        assert!(read_back.items.is_empty());
        assert_eq!(
            groups_of(&read_back),
            [
                ("Physique", false, vec!["c.txt", "d.txt"]),
                ("Anglais", true, vec!["a.txt", "b.txt"]),
            ]
        );
        assert_eq!(kept(&data(&scratch)), (4, 2));
    }

    #[test]
    fn a_file_written_before_there_were_groups_still_loads() {
        let scratch = Scratch::new("shelf-slice-1");
        let file = scratch.file("a.txt", "a");
        let text = serde_json::json!({ "rows": [{ "path": file }, { "path": scratch.dir().join("gone.txt") }] });
        scratch.file(FILE, &text.to_string());

        let shelf = Shelf::load(scratch.dir());

        assert_eq!(names(&shelf), ["a.txt", "gone.txt"]);
        assert!(shelf.groups.is_empty());
        assert!(!scratch.dir().join(OLD).exists());
    }

    #[test]
    fn a_path_is_on_the_shelf_once() {
        let scratch = Scratch::new("shelf-once");
        let files = ["a.txt", "b.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add(&files);
        shelf.keep_as_group("English");

        // In a group already: not added again with no group.
        shelf.add(&files);
        assert!(shelf.items.is_empty());

        // The same in a file written by hand: the first place a path is named at is the one it has.
        let (a, b) = (&files[0], &files[1]);
        let twice = serde_json::json!({
            "rows": [{ "path": a }],
            "groups": [{ "name": "English", "rows": [{ "path": a }, { "path": b }, { "path": b }] }],
        });
        scratch.file(FILE, &twice.to_string());
        let read_back = Shelf::load(scratch.dir());
        assert_eq!(names(&read_back), ["a.txt"]);
        assert_eq!(groups_of(&read_back), [("English", false, vec!["b.txt"])]);
    }

    #[test]
    fn a_drop_on_a_group_lands_at_its_end_and_moves_a_file_that_is_on_the_shelf() {
        let scratch = Scratch::new("shelf-drop");
        let files = ["a.txt", "b.txt", "c.txt", "d.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add(&files[..1]);
        shelf.keep_as_group("English");
        shelf.add(&files[1..2]);
        shelf.keep_as_group("Physique");
        shelf.add(&files[2..3]);
        let english = shelf.groups[1].id;
        shelf.fold_group(english, true);

        // A new file, one with no group, one of another group, and one that is in this group already.
        shelf.add_to_group([&files[3], &files[2], &files[1], &files[0]], english);
        assert!(shelf.items.is_empty());
        assert_eq!(
            groups_of(&shelf),
            [
                ("Physique", false, vec![]),
                ("English", true, vec!["a.txt", "d.txt", "c.txt", "b.txt"])
            ]
        );

        // Dropped where there is no group, a file that is in a group stays there.
        shelf.add(&files[..1]);
        // On a group that is gone, a file lands with no group.
        shelf.remove(shelf.groups[1].items[1].id);
        shelf.add_to_group(&files[3..], 999);
        assert_eq!(names(&shelf), ["d.txt"]);
        assert_eq!(
            groups_of(&Shelf::load(&data(&scratch)))[1].2,
            ["a.txt", "c.txt", "b.txt"]
        );
    }

    #[test]
    fn a_row_moves_to_the_end_of_where_it_goes() {
        let scratch = Scratch::new("shelf-move");
        let files = ["a.txt", "b.txt", "c.txt", "d.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        shelf.add(&files[..2]);
        shelf.keep_as_group("English");
        shelf.add(&files[2..]);
        let english = shelf.groups[0].id;
        let (a, c) = (shelf.groups[0].items[0].id, shelf.items[0].id);
        shelf.fold_group(english, true);

        // Into a group, which unfolds. Out of it. To a group that is not there: it stays where it is.
        shelf.move_row(c, Some(english));
        shelf.move_row(a, None);
        shelf.move_row(a, Some(999));
        assert_eq!(names(&shelf), ["d.txt", "a.txt"]);
        assert_eq!(groups_of(&shelf), [("English", false, vec!["b.txt", "c.txt"])]);

        // Into a group of its own, which goes first.
        let made = shelf.move_to_new_group(a).unwrap();
        assert_eq!(shelf.groups[0].id, made);

        let read_back = Shelf::load(&data(&scratch));
        assert_eq!(names(&read_back), ["d.txt"]);
        assert_eq!(
            groups_of(&read_back),
            [
                ("New group", false, vec!["a.txt"]),
                ("English", false, vec!["b.txt", "c.txt"])
            ]
        );
    }

    #[test]
    fn a_removed_group_comes_back_at_its_place_with_undo() {
        let scratch = Scratch::new("shelf-undo");
        let files = ["a.txt", "b.txt", "c.txt", "d.txt"].map(|name| scratch.file(name, "x"));
        let mut shelf = Shelf::load(&data(&scratch));
        for (file, name) in files[..3].iter().zip(["Third", "Second", "First"]) {
            shelf.add([file]);
            shelf.keep_as_group(name);
        }
        let second = shelf.groups[1].id;
        shelf.add(&files[3..]);
        shelf.move_row(shelf.items[0].id, Some(second));

        shelf.remove_group(second);
        assert_eq!(
            groups_of(&shelf),
            [("First", false, vec!["c.txt"]), ("Third", false, vec!["a.txt"])]
        );
        // Its rows are off the shelf, in the file too, and the files are still on the disk.
        assert_eq!(kept(&data(&scratch)), (2, 2));
        assert!(files[1].exists());

        // One of its files is dropped on the shelf again before Undo: it is not there twice afterwards.
        shelf.add(&files[3..]);
        shelf.restore_group(second);
        assert_eq!(names(&shelf), ["d.txt"]);
        assert_eq!(
            groups_of(&shelf),
            [
                ("First", false, vec!["c.txt"]),
                ("Second", false, vec!["b.txt"]),
                ("Third", false, vec!["a.txt"]),
            ]
        );
        assert_eq!(kept(&data(&scratch)), (4, 3));

        // Undo works once.
        shelf.restore_group(second);
        assert_eq!(shelf.groups.len(), 3);
    }
}
