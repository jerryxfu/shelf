//! What Sift says in a notification when new files arrive, and what it remembers of the notifications it posted.
//!
//! Sift only speaks up when it has a guess: the file's name names exactly one folder, or names exactly one of them
//! whole, or a model is sure of a folder. Then one click on the notification's button files it. A file with no
//! guess gets no notification: the dot on the tray icon is enough, and Sift does not pick for the person.
//!
//! When Sift is set to move such files by itself, the notification says where the file went, with Undo.
//!
//! Plain Rust: nothing here posts anything.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use super::{listing::Row, order::Choice};

/// Where Sift thinks a file goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Guess {
    /// The file's name.
    pub file: String,
    /// The folder's name, as on its button.
    pub folder: String,
    pub path: PathBuf,
    /// Why, in a few words, when the guess is a model's. `None` when the file's name names the folder.
    pub reason: Option<String>,
}

/// The guess for a file: the folder its name names, or else the folder a model is sure of.
pub fn guess(row: &Row) -> Option<Guess> {
    let (choice, reason) = match named(&row.choices) {
        Some(choice) => (choice, None),
        None => {
            let sure = |choice: &&Choice| choice.model.as_ref().is_some_and(|said| said.sure);
            let choice = row.choices.iter().find(sure)?;
            (choice, choice.model.as_ref().map(|said| said.reason.clone()))
        }
    };
    Some(Guess {
        file: row.name.clone(),
        folder: choice.name.clone(),
        path: choice.path.clone(),
        reason,
    })
}

/// The folder a file's name names: the one folder it names whole, or by a keyword. With none named that surely,
/// the one folder it names at all. Two folders named as surely as each other give none.
pub fn named(choices: &[Choice]) -> Option<&Choice> {
    let named = || choices.iter().filter(|choice| choice.named);
    only(named().filter(|choice| choice.whole)).or_else(|| only(named()))
}

/// The folder, when there is exactly one.
fn only<'a>(mut folders: impl Iterator<Item = &'a Choice>) -> Option<&'a Choice> {
    match (folders.next(), folders.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// What to say about the files that just arrived.
#[derive(Debug, PartialEq)]
pub enum News {
    /// One file has a guess: its own notification, with the button that files it.
    One(Guess),
    /// Several have one: a summary. How many files look like each folder, most first.
    Several(Vec<(String, usize)>),
}

/// What to say about these files, which all just arrived. `None` when none of them has a guess.
pub fn news(arrived: &[&Row]) -> Option<News> {
    let mut guesses: Vec<Guess> = arrived.iter().filter_map(|row| guess(row)).collect();
    if guesses.len() <= 1 {
        return guesses.pop().map(News::One);
    }
    let mut folders: Vec<(String, usize)> = Vec::new();
    for guess in guesses {
        match folders.iter_mut().find(|(folder, _)| *folder == guess.folder) {
            Some((_, files)) => *files += 1,
            None => folders.push((guess.folder, 1)),
        }
    }
    // This sort keeps the order of the folders that have as many files.
    folders.sort_by_key(|(_, files)| std::cmp::Reverse(*files));
    Some(News::Several(folders))
}

/// The title and the text of the notification. `watched` is the watched folder's name, such as "Downloads".
pub fn words(news: &News, watched: &str) -> (String, String) {
    match news {
        News::One(guess) => (
            guess.file.clone(),
            match &guess.reason {
                Some(reason) => format!("Looks like {}: {reason}.", guess.folder),
                None => format!("New in {watched}. Looks like {}.", guess.folder),
            },
        ),
        News::Several(folders) => {
            let files: usize = folders.iter().map(|(_, files)| files).sum();
            // "2 look like Physique, 1 looks like Chimie." Three folders at most, then "and more".
            let mut parts: Vec<String> = (folders.iter().take(3))
                .map(|(folder, files)| format!("{files} {} like {folder}", if *files == 1 { "looks" } else { "look" }))
                .collect();
            if folders.len() > 3 {
                parts.push("and more".to_owned());
            }
            (
                format!("{files} new files in {watched}"),
                format!("{}.", parts.join(", ")),
            )
        }
    }
}

/// The title and the text of the notification that says Sift moved files by itself. For one file, the title says
/// where it went. For several, how many went to each folder, most first.
pub fn moved_words(moved: &[Guess]) -> (String, String) {
    if let [only] = moved {
        let text = match &only.reason {
            Some(reason) => format!("{}\n{}.", only.file, capital(reason)),
            None => only.file.clone(),
        };
        return (format!("Moved to {}", only.folder), text);
    }
    let mut folders: Vec<(&str, usize)> = Vec::new();
    for guess in moved {
        match folders.iter_mut().find(|(folder, _)| *folder == guess.folder) {
            Some((_, files)) => *files += 1,
            None => folders.push((&guess.folder, 1)),
        }
    }
    folders.sort_by_key(|(_, files)| std::cmp::Reverse(*files));
    let mut parts: Vec<String> = (folders.iter().take(3))
        .map(|(folder, files)| format!("{files} to {folder}"))
        .collect();
    if folders.len() > 3 {
        parts.push("and more".to_owned());
    }
    (format!("Moved {} files", moved.len()), format!("{}.", parts.join(", ")))
}

/// A text with its first letter as a capital, to start a sentence.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// What a posted notification is about, for when it is clicked.
#[derive(Debug, Clone, PartialEq)]
pub enum About {
    /// A file with its guess. The button files it.
    File(Guess),
    /// A file Sift filed from a notification. The button puts it back.
    Moved {
        /// The id of the move in the action log.
        action: u64,
        file: String,
    },
}

/// What Sift remembers while it runs: the new files it has seen, and the notifications it posted.
#[derive(Default)]
pub struct Told {
    /// False until the first look: the files found then were there before Shelf started, and are not news.
    looked: bool,
    /// Every new file seen so far, by its name and the moment it arrived. A file is only news once: one that Undo
    /// puts back keeps its moment, so it is not announced again.
    seen: HashSet<(String, u64)>,
    /// The notifications that still mean something, by their name.
    posted: HashMap<String, About>,
}

impl Told {
    /// Of the new files as they are now, the ones not seen before. They are seen from now on.
    pub fn unseen<'a>(&mut self, fresh: &'a [Row]) -> Vec<&'a Row> {
        let first_look = !self.looked;
        self.looked = true;
        let unseen: Vec<&Row> = (fresh.iter())
            .filter(|row| self.seen.insert((row.name.clone(), row.arrived)))
            .collect();
        if first_look { Vec::new() } else { unseen }
    }

    /// Remembers what a notification is about.
    pub fn posted(&mut self, id: String, about: About) {
        self.posted.insert(id, about);
    }

    /// What a notification is about, which it then no longer is: it was clicked. `None` for one Sift does not
    /// remember, as after Shelf was started again.
    pub fn take(&mut self, id: &str) -> Option<About> {
        self.posted.remove(id)
    }

    /// Forgets the notifications about files that are no longer new: filed in the panel, put aside, or gone. Gives
    /// their names, to take them off the screen.
    pub fn outdated(&mut self, fresh: &[Row]) -> Vec<String> {
        let gone: Vec<String> = (self.posted.iter())
            .filter(|(_, about)| match about {
                About::File(guess) => !fresh.iter().any(|row| row.name == guess.file),
                About::Moved { .. } => false,
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &gone {
            self.posted.remove(id);
        }
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A new file, with the folders its name names first.
    fn row(name: &str, named: &[&str]) -> Row {
        let choice = |folder: &str, named: bool| Choice {
            name: folder.to_owned(),
            path: PathBuf::from("/school").join(folder),
            place: 0,
            named,
            whole: named,
            model: None,
        };
        let mut choices: Vec<Choice> = named.iter().map(|folder| choice(folder, true)).collect();
        choices.push(choice("English", false));
        Row {
            path: PathBuf::from("/downloads").join(name),
            name: name.to_owned(),
            size: 7,
            arrived: 1000,
            choices,
            asking: false,
            ask: false,
        }
    }

    #[test]
    fn a_file_has_a_guess_only_when_its_name_names_one_folder() {
        let one = guess(&row("Physique - labo 3.pdf", &["Physique"])).unwrap();
        assert_eq!(one.folder, "Physique");
        assert_eq!(one.path, PathBuf::from("/school/Physique"));

        assert_eq!(guess(&row("scan_0042.pdf", &[])), None);
        // Two folders named whole: Sift does not pick.
        let mut two = row("Physique Chimie exam.pdf", &["Physique", "Chimie"]);
        assert_eq!(guess(&two), None);
        // One of them named by a word that only stands for it: the whole one is the guess.
        two.choices[1].whole = false;
        assert_eq!(guess(&two).unwrap().folder, "Physique");
    }

    #[test]
    fn a_folder_a_model_is_sure_of_is_a_guess_and_one_it_is_not_sure_of_is_not() {
        let mut scan = row("scan_0042.pdf", &[]);
        scan.choices[0].model = Some(crate::modules::sift::order::Said {
            sure: false,
            reason: "an essay, perhaps".to_owned(),
        });
        assert_eq!(guess(&scan), None);

        scan.choices[0].model.as_mut().unwrap().sure = true;
        let sure = guess(&scan).unwrap();
        assert_eq!(sure.folder, "English");
        assert_eq!(
            words(&News::One(sure), "Downloads").1,
            "Looks like English: an essay, perhaps."
        );
    }

    #[test]
    fn the_news_is_one_file_with_its_button_or_a_summary_or_nothing() {
        let lab = row("Physique - labo 3.pdf", &["Physique"]);
        let scan = row("scan_0042.pdf", &[]);
        let quiz = row("chimie quiz.pdf", &["Chimie"]);
        let notes = row("phys notes.pdf", &["Physique"]);

        assert_eq!(news(&[&scan]), None);

        // The file with no guess does not count: the other gets its own notification.
        let one = news(&[&scan, &lab]).unwrap();
        assert_eq!(
            words(&one, "Downloads"),
            (
                "Physique - labo 3.pdf".to_owned(),
                "New in Downloads. Looks like Physique.".to_owned()
            )
        );
        assert!(matches!(one, News::One(_)));

        let several = news(&[&quiz, &lab, &scan, &notes]).unwrap();
        assert_eq!(
            words(&several, "Downloads"),
            (
                "3 new files in Downloads".to_owned(),
                "2 look like Physique, 1 looks like Chimie.".to_owned()
            )
        );
    }

    #[test]
    fn a_file_is_news_once_and_never_at_the_first_look() {
        let mut told = Told::default();
        let old = row("was-there.pdf", &["Physique"]);
        let lab = row("Physique - labo 3.pdf", &["Physique"]);

        // What is there when Shelf starts is not news.
        assert!(told.unseen(std::slice::from_ref(&old)).is_empty());

        let fresh = [old, lab];
        let unseen = told.unseen(&fresh);
        assert_eq!(unseen.len(), 1);
        assert_eq!(unseen[0].name, "Physique - labo 3.pdf");
        // Seen now, also after it left and came back with the moment it had: that is what Undo does.
        assert!(told.unseen(&fresh[..1]).is_empty());
        assert!(told.unseen(&fresh).is_empty());
    }

    #[test]
    fn a_notification_about_a_file_that_is_no_longer_new_is_outdated() {
        let mut told = Told::default();
        let lab = row("Physique - labo 3.pdf", &["Physique"]);
        told.posted("sift-file:lab".to_owned(), About::File(guess(&lab).unwrap()));
        told.posted(
            "sift-moved:4".to_owned(),
            About::Moved {
                action: 4,
                file: "old.pdf".to_owned(),
            },
        );

        assert!(told.outdated(std::slice::from_ref(&lab)).is_empty());
        // Filed in the panel: its notification goes. The one with Undo stays.
        assert_eq!(told.outdated(&[]), ["sift-file:lab"]);
        assert_eq!(told.take("sift-file:lab"), None);
        assert!(told.take("sift-moved:4").is_some());
    }
}
