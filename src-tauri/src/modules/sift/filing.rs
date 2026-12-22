//! Filing a file into a folder.
//!
//! The move itself is the action log's job: it refuses to overwrite, it writes the move down, and it can undo it.
//!
//! A model's guess is written down with the move. `tally` counts from the log how often the model was right.

use std::path::Path;

use super::{MODULE, guess::Guessed};
use crate::{
    log::{Action, ActionLog, Error, Guess},
    names::own_name,
};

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

/// Why a file was moved into `folder`, for the person reading the action log. With a guess from a model, it also
/// says what the model said, next to what the person chose.
pub fn reason(by: By, folder: &Path, guessed: Option<&Guessed>) -> String {
    let said = guessed.map(|guessed| format!("The model said {}: {}", own_name(&guessed.path), guessed.reason));
    let chosen = own_name(folder);
    match (by, said) {
        (By::Person, None) => format!("You chose {chosen}"),
        (By::Person, Some(said)) => format!("You chose {chosen}. {said}"),
        (By::Sift, Some(said)) => said,
        (By::Sift, None) => format!("Its name names {chosen}"),
    }
}

/// How many guesses were right, out of how many.
#[derive(Debug, Default, PartialEq)]
pub struct Count {
    pub right: u32,
    pub all: u32,
}

/// How often a model's guess was the folder a file went to.
#[derive(Debug, Default, PartialEq)]
pub struct Tally {
    /// Every guess.
    pub guesses: Count,
    /// Of those, the ones the model was sure of.
    pub sure: Count,
}

/// Counts the model's hits and misses from the action log, oldest line first.
///
/// - A hit: the file went into the folder the model guessed, by a click or by itself, and stayed there.
/// - A miss: the person chose another folder, or put back a file Sift had moved by itself.
/// - Not counted: a file with no guess, and a move the person made and then took back. What they choose next counts.
///
/// A file counts once: after Sift's own move was put back, the click that then moves the file is not a second miss.
pub fn tally(actions: &[Action]) -> Tally {
    let undone: Vec<u64> = actions.iter().filter_map(|action| action.undoes).collect();
    // Where the files that Sift moved by itself were put back to. Each is a miss already.
    let mut put_back: Vec<&Path> = Vec::new();
    let mut tally = Tally::default();
    for action in actions {
        let Some(guess) = &action.guess else {
            continue;
        };
        let was_undone = undone.contains(&action.id);
        if guess.by_itself {
            if was_undone {
                put_back.push(&action.from);
            }
        } else {
            let counted = put_back.iter().position(|file| *file == action.from);
            if let Some(counted) = counted {
                put_back.remove(counted);
            }
            if was_undone || counted.is_some() {
                continue;
            }
        }
        let right = !was_undone && action.to.parent() == Some(&guess.folder);
        tally.guesses.add(right);
        if guess.sure {
            tally.sure.add(right);
        }
    }
    tally
}

impl Count {
    fn add(&mut self, right: bool) {
        self.all += 1;
        self.right += u32::from(right);
    }
}

/// The count in one line, for the AI page of the settings window.
pub fn tally_line(tally: &Tally) -> String {
    let Count { right, all } = tally.guesses;
    if all == 0 {
        return "No guesses to count yet.".to_owned();
    }
    let times = if right == 1 { "time" } else { "times" };
    let line = format!("The model was right {right} {times} out of {all}.");
    match tally.sure {
        Count { all: 0, .. } => line,
        Count { right, all } => format!("{line} When sure: {right} out of {all}."),
    }
}

/// Moves `file` into `folder` under the same name, and writes it down as Sift's doing, with `reason` and what
/// a model had guessed.
///
/// Refuses when a file of that name is already in the folder, unless `keep_both`: the file then gets the first
/// number that is free, as `lab (1).pdf`. Either way nothing is replaced, and the file in the folder is not touched.
pub fn file_into(
    log: &mut ActionLog,
    file: &Path,
    folder: &Path,
    keep_both: bool,
    reason: &str,
    guess: Option<&Guess>,
) -> Result<Action, Error> {
    let Some(name) = file.file_name() else {
        return Err(Error::Missing(file.to_path_buf()));
    };

    let moved = log.move_file(MODULE.id, file, &folder.join(name), reason, guess.cloned());
    if !keep_both || !matches!(moved, Err(Error::InTheWay(_))) {
        return moved;
    }
    // The log says so each time a name is taken, so no number is ever given twice.
    for number in 1..=NUMBERS {
        match log.move_file(
            MODULE.id,
            file,
            &folder.join(numbered(Path::new(name), number)),
            reason,
            guess.cloned(),
        ) {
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
        let action = file_into(&mut log, &file, &folder, false, &you_chose, None).unwrap();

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

        let refused = file_into(&mut log, &file, &folder, false, "You chose Physique", None);

        assert!(matches!(refused, Err(Error::InTheWay(_))));
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "already there");

        // Kept next to it: the first number that is free, and Undo gives the file its own name back.
        fs::write(folder.join("lab (1).pdf"), "there too").unwrap();
        let kept = file_into(&mut log, &file, &folder, true, "You chose Physique", None).unwrap();

        assert_eq!(kept.to, folder.join("lab (2).pdf"));
        assert_eq!(fs::read_to_string(folder.join("lab.pdf")).unwrap(), "already there");
        assert_eq!(fs::read_to_string(folder.join("lab (1).pdf")).unwrap(), "there too");
        log.undo(kept.id).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    }

    #[test]
    fn the_reason_says_what_the_model_said_next_to_what_was_chosen() {
        let physique = Path::new("/school/Autumn/Physique");
        let guessed = Guessed {
            path: "/school/Autumn/Chimie".into(),
            sure: true,
            reason: "a lab report".to_owned(),
        };

        assert_eq!(
            reason(By::Person, physique, Some(&guessed)),
            "You chose Physique. The model said Chimie: a lab report"
        );
        assert_eq!(
            reason(By::Sift, &guessed.path, Some(&guessed)),
            "The model said Chimie: a lab report"
        );
        assert_eq!(reason(By::Sift, physique, None), "Its name names Physique");
    }

    #[test]
    fn the_models_hits_and_misses_are_counted_from_the_log() {
        // A line of the log: a file moved from Downloads into a folder of /school, with the folder a model guessed.
        fn moved(id: u64, file: &str, folder: &str, guess: Option<(&str, bool)>) -> Action {
            Action {
                id,
                at: "2026-12-02T10:00:00Z".to_owned(),
                module: "sift".to_owned(),
                from: Path::new("/downloads").join(file),
                to: Path::new("/school").join(folder).join(file),
                reason: "why".to_owned(),
                undoes: None,
                guess: guess.map(|(folder, sure)| Guess {
                    folder: Path::new("/school").join(folder),
                    sure,
                    by_itself: false,
                }),
            }
        }
        // A file Sift moved by itself, on a sure guess.
        fn by_itself(id: u64, file: &str, folder: &str) -> Action {
            let mut action = moved(id, file, folder, Some((folder, true)));
            action.guess.as_mut().unwrap().by_itself = true;
            action
        }
        // The line Undo adds: the file goes back where the move took it from.
        fn undo(id: u64, of: &Action) -> Action {
            Action {
                id,
                from: of.to.clone(),
                to: of.from.clone(),
                undoes: Some(of.id),
                guess: None,
                ..of.clone()
            }
        }
        assert_eq!(tally_line(&tally(&[])), "No guesses to count yet.");

        let taken_back = moved(5, "e.pdf", "English", Some(("Autumn/Chimie", true)));
        let put_back = by_itself(9, "g.pdf", "Autumn/Chimie");
        let (undo_6, undo_10) = (undo(6, &taken_back), undo(10, &put_back));
        let log = [
            // No guess from a model: not counted.
            moved(1, "a.pdf", "Autumn/Chimie", None),
            // The person chose the model's folder: a hit. Another folder, or one of the same name: a miss.
            moved(2, "b.pdf", "Autumn/Chimie", Some(("Autumn/Chimie", true))),
            moved(3, "c.pdf", "English", Some(("Histoire", false))),
            moved(4, "d.pdf", "Autumn/Chimie", Some(("Spring/Chimie", false))),
            // Chosen, then taken back: not counted. The next choice for that file is.
            taken_back,
            undo_6,
            moved(7, "e.pdf", "Autumn/Chimie", Some(("Autumn/Chimie", true))),
            // Moved by Sift itself and left there: a hit.
            by_itself(8, "f.pdf", "Autumn/Chimie"),
            // Moved by Sift itself and put back: a miss, once, whatever folder the person then chooses.
            put_back,
            undo_10,
            moved(11, "g.pdf", "English", Some(("Autumn/Chimie", true))),
        ];

        let counted = tally(&log);
        assert_eq!(counted.guesses, Count { right: 3, all: 6 });
        assert_eq!(counted.sure, Count { right: 3, all: 4 });
        assert_eq!(
            tally_line(&counted),
            "The model was right 3 times out of 6. When sure: 3 out of 4."
        );
        assert_eq!(tally_line(&tally(&log[2..3])), "The model was right 0 times out of 1.");
    }
}
