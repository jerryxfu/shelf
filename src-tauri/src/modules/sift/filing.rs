//! Filing a file into a folder.
//!
//! The move itself is the action log's job: it refuses to overwrite, it writes the move down, and it can undo it.

use std::path::Path;

use super::MODULE;
use crate::log::{Action, ActionLog, Error};

/// How many numbers are tried for a file that is kept next to one of the same name.
const NUMBERS: u32 = 99;

/// Who decided where a file goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum By {
    /// The person, with a click on a folder's button or on a notification's.
    Person,
    /// Sift, on a sure guess, when it is set to move files by itself.
    Sift,
}

/// What a model said about a file, for the reason written in the log.
pub struct Said<'a> {
    /// The folder it guessed.
    pub folder: &'a Path,
    pub reason: &'a str,
}

/// Why a file was moved into `folder`, as the action log keeps it. With a guess from a model, the log also keeps
/// what the model said, next to what the person chose: that is how to count, later, how often it was right.
pub fn reason(by: By, folder: &Path, model: Option<&Said>) -> String {
    let own_name = |folder: &Path| {
        let name = folder.file_name().unwrap_or(folder.as_os_str());
        name.to_string_lossy().into_owned()
    };
    let said = model.map(|said| format!("The model said {}: {}", own_name(said.folder), said.reason));
    let chosen = own_name(folder);
    match (by, said) {
        (By::Person, None) => format!("You chose {chosen}"),
        (By::Person, Some(said)) => format!("You chose {chosen}. {said}"),
        (By::Sift, Some(said)) => said,
        (By::Sift, None) => format!("Its name names {chosen}"),
    }
}

/// Moves `file` into `folder` under the same name, and writes it down as Sift's doing, with `reason`.
///
/// Refuses when a file of that name is already in the folder, unless `keep_both`: the file then gets the first
/// number that is free, as `lab (1).pdf`. Either way nothing is replaced, and the file in the folder is not touched.
pub fn file_into(
    log: &mut ActionLog,
    file: &Path,
    folder: &Path,
    keep_both: bool,
    reason: &str,
) -> Result<Action, Error> {
    let Some(name) = file.file_name() else {
        return Err(Error::Missing(file.to_path_buf()));
    };

    let moved = log.move_file(MODULE.id, file, &folder.join(name), reason);
    if !keep_both || !matches!(moved, Err(Error::InTheWay(_))) {
        return moved;
    }
    // The log says so each time a name is taken, so no number is ever given twice.
    for number in 1..=NUMBERS {
        match log.move_file(MODULE.id, file, &folder.join(numbered(Path::new(name), number)), reason) {
            Err(Error::InTheWay(_)) => {}
            moved => return moved,
        }
    }
    moved
}

/// A file's name with a number before its ending: `lab (1).pdf`.
fn numbered(name: &Path, number: u32) -> String {
    let stem = name.file_stem().unwrap_or(name.as_os_str()).to_string_lossy();
    match name.extension() {
        Some(ending) => format!("{stem} ({number}).{}", ending.to_string_lossy()),
        None => format!("{stem} ({number})"),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::scratch::Scratch;

    #[test]
    fn a_file_goes_into_the_folder_under_its_own_name_and_can_come_back() {
        let scratch = Scratch::new("sift-file-into");
        let file = scratch.file("lab.pdf", "the lab");
        let folder = scratch.dir().join("Physique");
        fs::create_dir(&folder).unwrap();
        let mut log = ActionLog::new(&scratch.dir().join("data"));

        let you_chose = reason(By::Person, &folder, None);
        let action = file_into(&mut log, &file, &folder, false, &you_chose).unwrap();

        assert!(!file.exists());
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "the lab");
        assert_eq!(action.module, "sift");
        assert_eq!(action.reason, "You chose Physique");

        log.undo(action.id).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "the lab");
        assert!(!folder.join("lab.pdf").exists());
    }

    #[test]
    fn a_file_of_the_same_name_in_the_folder_is_never_replaced() {
        let scratch = Scratch::new("sift-in-the-way");
        let file = scratch.file("lab.pdf", "new");
        let folder = scratch.dir().join("Physique");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("lab.pdf"), "already there").unwrap();
        let mut log = ActionLog::new(&scratch.dir().join("data"));

        let refused = file_into(&mut log, &file, &folder, false, "You chose Physique");

        assert!(matches!(refused, Err(Error::InTheWay(_))));
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "already there");

        // Kept next to it: the first number that is free, and Undo gives the file its own name back.
        fs::write(folder.join("lab (1).pdf"), "there too").unwrap();
        let kept = file_into(&mut log, &file, &folder, true, "You chose Physique").unwrap();

        assert_eq!(kept.to, folder.join("lab (2).pdf"));
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "already there");
        assert_eq!(fs::read_to_string(folder.join("lab (1).pdf")).unwrap(), "there too");
        log.undo(kept.id).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    }

    #[test]
    fn the_log_keeps_what_the_model_said_next_to_what_was_chosen() {
        let physique = Path::new("/school/Autumn/Physique");
        let said = Said {
            folder: Path::new("/school/Autumn/Chimie"),
            reason: "a lab report",
        };

        assert_eq!(
            reason(By::Person, physique, Some(&said)),
            "You chose Physique. The model said Chimie: a lab report"
        );
        assert_eq!(
            reason(By::Sift, said.folder, Some(&said)),
            "The model said Chimie: a lab report"
        );
        assert_eq!(reason(By::Sift, physique, None), "Its name names Physique");
    }
}
