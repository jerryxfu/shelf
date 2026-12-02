//! Filing a file into a folder.
//!
//! The move itself is the action log's job: it refuses to overwrite, it writes the move down, and it can undo it.
//!
//! The reason written with each move says what a model guessed, when one did. `tally` reads those reasons back, to
//! count how often the model was right.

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

/// How a reason starts to say what a model guessed: the folder's own name follows, then `: ` and the model's words.
/// `reason` writes it and `tally` reads it.
const MODEL_SAID: &str = "The model said ";

/// A folder's own name, as a reason says it: not the name on its button.
fn own_name(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Why a file was moved into `folder`, as the action log keeps it. With a guess from a model, the log also keeps
/// what the model said, next to what the person chose: `tally` counts from it how often the model was right.
pub fn reason(by: By, folder: &Path, model: Option<&Said>) -> String {
    let said = model.map(|said| format!("{MODEL_SAID}{}: {}", own_name(said.folder), said.reason));
    let chosen = own_name(folder);
    match (by, said) {
        (By::Person, None) => format!("You chose {chosen}"),
        (By::Person, Some(said)) => format!("You chose {chosen}. {said}"),
        (By::Sift, Some(said)) => said,
        (By::Sift, None) => format!("Its name names {chosen}"),
    }
}

/// How often a model's guess was the folder a file went to.
#[derive(Debug, Default, PartialEq)]
pub struct Tally {
    pub hits: u32,
    pub misses: u32,
}

/// What a line of the log says about a model's guess.
enum Guess {
    /// The person chose a folder for a file the model had a guess for: the same folder, or another.
    Chosen { same: bool },
    /// Sift moved the file by itself, into the folder the model guessed.
    ByItself,
}

/// What this line of the log says about a model's guess. `None` when there was no guess, and for a line that is
/// not a move of Sift's.
fn guess_in(action: &Action) -> Option<Guess> {
    if action.module != MODULE.id || action.undoes.is_some() {
        return None;
    }
    if action.reason.starts_with(MODEL_SAID) {
        return Some(Guess::ByItself);
    }
    // "You chose English. The model said Histoire: ...". The folder chosen is the one the file went into.
    let chosen = own_name(action.to.parent()?);
    let said = (action.reason).strip_prefix(&format!("You chose {chosen}. {MODEL_SAID}"))?;
    Some(Guess::Chosen {
        same: said.starts_with(&format!("{chosen}: ")),
    })
}

/// Counts the model's hits and misses from the action log, oldest line first.
///
/// - A hit: the file went into the folder the model guessed, by a click or by itself, and stayed there.
/// - A miss: the person chose another folder, or put back a file Sift had moved by itself.
/// - Not counted: a file with no guess, and a move the person made and then took back. What they choose next counts.
///
/// A file counts once: after Sift's own move was put back, the click that then moves the file is not a second miss.
/// The log does not say whether the model was sure, so a guess it was not sure of counts as any other.
pub fn tally(actions: &[Action]) -> Tally {
    let undone: Vec<u64> = actions.iter().filter_map(|action| action.undoes).collect();
    // Where the files that Sift moved by itself were put back to. Each is a miss already.
    let mut put_back: Vec<&Path> = Vec::new();
    let mut tally = Tally::default();
    for action in actions {
        let was_undone = undone.contains(&action.id);
        let hit = match guess_in(action) {
            None => continue,
            Some(Guess::ByItself) => {
                if was_undone {
                    put_back.push(&action.from);
                }
                !was_undone
            }
            Some(Guess::Chosen { same }) => {
                let counted = put_back.iter().position(|file| *file == action.from);
                if let Some(counted) = counted {
                    put_back.remove(counted);
                }
                if was_undone || counted.is_some() {
                    continue;
                }
                same
            }
        };
        if hit {
            tally.hits += 1;
        } else {
            tally.misses += 1;
        }
    }
    tally
}

/// The count in one line, for the AI page of the settings window.
pub fn tally_line(tally: &Tally) -> String {
    let all = tally.hits + tally.misses;
    match (tally.hits, all) {
        (_, 0) => "No guesses to count yet.".to_owned(),
        (1, _) => format!("The model was right 1 time out of {all}."),
        (hits, _) => format!("The model was right {hits} times out of {all}."),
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

    #[test]
    fn the_models_hits_and_misses_are_counted_from_the_log() {
        // A line of the log: a file moved from Downloads into a folder of /school.
        fn moved(id: u64, file: &str, folder: &str, reason: &str) -> Action {
            Action {
                id,
                at: "2026-12-02T10:00:00Z".to_owned(),
                module: "sift".to_owned(),
                from: Path::new("/downloads").join(file),
                to: Path::new("/school").join(folder).join(file),
                reason: reason.to_owned(),
                undoes: None,
            }
        }
        // The line Undo adds: the file goes back where the move took it from.
        fn undo(id: u64, of: &Action) -> Action {
            Action {
                id,
                from: of.to.clone(),
                to: of.from.clone(),
                reason: format!("Undo of action {}", of.id),
                undoes: Some(of.id),
                ..of.clone()
            }
        }
        assert_eq!(tally_line(&tally(&[])), "No guesses to count yet.");

        let taken_back = moved(
            6,
            "f.pdf",
            "English",
            "You chose English. The model said Chimie: a lab report",
        );
        let by_itself = moved(10, "h.pdf", "Chimie", "The model said Chimie: a lab report");
        let (undo_7, undo_11) = (undo(7, &taken_back), undo(11, &by_itself));
        let log = [
            // No guess from a model: not counted.
            moved(1, "a.pdf", "Chimie", "You chose Chimie"),
            moved(2, "b.pdf", "Chimie", "Its name names Chimie"),
            // The person chose the model's folder: a hit. Another folder, or one whose name starts the same: a miss.
            moved(
                3,
                "c.pdf",
                "Chimie",
                "You chose Chimie. The model said Chimie: a lab report",
            ),
            moved(
                4,
                "d.pdf",
                "English",
                "You chose English. The model said Histoire: the French Revolution",
            ),
            moved(
                5,
                "e.pdf",
                "Chimie",
                "You chose Chimie. The model said Chimie 2: a lab report",
            ),
            // Chosen, then taken back: not counted. The next choice for that file is.
            taken_back,
            undo_7,
            moved(
                8,
                "f.pdf",
                "Chimie",
                "You chose Chimie. The model said Chimie: a lab report",
            ),
            // Moved by Sift itself and left there: a hit.
            moved(9, "g.pdf", "Chimie", "The model said Chimie: a lab report"),
            // Moved by Sift itself and put back: a miss, once, whatever folder the person then chooses.
            by_itself,
            undo_11,
            moved(
                12,
                "h.pdf",
                "English",
                "You chose English. The model said Chimie: a lab report",
            ),
            // Another module's move says nothing about the model.
            Action {
                module: "shelf".to_owned(),
                ..moved(13, "i.pdf", "Chimie", "The model said Chimie: a lab report")
            },
        ];

        let counted = tally(&log);
        assert_eq!(counted, Tally { hits: 3, misses: 3 });
        assert_eq!(tally_line(&counted), "The model was right 3 times out of 6.");
        assert_eq!(
            tally_line(&Tally { hits: 1, misses: 0 }),
            "The model was right 1 time out of 1."
        );

        // What `reason` writes today is what `tally` reads.
        let (chimie, english) = (Path::new("/school/Chimie"), Path::new("/school/English"));
        let said = Said {
            folder: chimie,
            reason: "a lab report",
        };
        let written = [
            moved(1, "a.pdf", "Chimie", &reason(By::Person, chimie, Some(&said))),
            moved(2, "b.pdf", "English", &reason(By::Person, english, Some(&said))),
            moved(3, "c.pdf", "Chimie", &reason(By::Sift, chimie, Some(&said))),
        ];
        assert_eq!(tally(&written), Tally { hits: 2, misses: 1 });
    }
}
