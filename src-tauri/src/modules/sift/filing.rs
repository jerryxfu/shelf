//! Filing a file into a folder.
//!
//! The move itself is the action log's job: it refuses to overwrite, it writes the move down, and it can undo it.

use std::path::Path;

use super::MODULE;
use crate::log::{Action, ActionLog, Error};

/// Moves `file` into `folder` under the same name, and writes it down as Sift's doing.
///
/// Refuses when a file of that name is already in the folder. Nothing is renamed to make room.
pub fn file_into(log: &mut ActionLog, file: &Path, folder: &Path) -> Result<Action, Error> {
    let Some(name) = file.file_name() else {
        return Err(Error::Missing(file.to_path_buf()));
    };
    let chosen = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();

    log.move_file(MODULE.id, file, &folder.join(name), &format!("You chose {chosen}"))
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

        let action = file_into(&mut log, &file, &folder).unwrap();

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

        let refused = file_into(&mut log, &file, &folder);

        assert!(matches!(refused, Err(Error::InTheWay(_))));
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "already there");
    }
}
