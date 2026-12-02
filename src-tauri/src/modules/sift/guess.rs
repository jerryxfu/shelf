//! Sift's question for a model: which folder does this file go in?
//!
//! The model gets what `clues.rs` gathered and the list of folders, numbered. It answers with a number, so it can
//! only pick a folder of the list, or 0 for none. Sift asks when a file's name names no folder by itself: `order.rs`
//! is instant and free, and comes first.
//!
//! A small model is led there in steps, each a field of its answer, in this order: what the file is about, the
//! subject that is, the folder, and whether it is sure. Left to pick the folder first, it goes by a word the file
//! and a folder share: a phys-ed course plan, full of "physique", went to Physique.
//!
//! Plain Rust. Writing the question and reading the answer need no model. Only `ask` waits for one.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{clues::Clues, folders::Folder, order};
use crate::modules::ai::{Model, Question, http};

/// The most tokens an answer may take: a few words of reason, a subject, a number and a word.
const MOST_TOKENS: u32 = 120;
/// How long the reason may be, in letters.
const REASON: usize = 120;

/// What the model is told. Worded for the smallest model, Gemma 4 E4B, on 45 made-up files: 14 names, 13 files
/// with their text, and 18 whose text has a word that means two things. Said this way it got 43 right and was
/// never wrong and sure. A small model follows these words to the letter, and every one of them was tried:
///
/// - "subject" must be called that. Called "field", the model wrote "unknown" for an essay on Macbeth.
/// - "unknown" must be allowed. Made to name a subject, the model made one up for `scan_0042.pdf`, and was sure.
/// - "sure" needs its example, without which the model says "maybe" to everything.
const TASK: &str = "You sort a downloaded file into one of a person's folders. Go by the file's name, its kind, \
    where it was downloaded from, and its text when given. Names may be in French or English.\n\
    - \"reason\": what the file is about, in English, in 8 words at most.\n\
    - \"subject\": the school subject or field it belongs to, in English, as \"physical education\" or \
    \"personal finance\". \"unknown\" when the clues do not say.\n\
    - \"folder\": the number of the one folder that is about the file's subject. 0 when no folder is, or when the \
    subject is unknown: most files belong in none, and a wrong folder is worse than none. Never pick a folder \
    because its name is general, or because it shares a word with the subject: its name must mean that subject.\n\
    - \"sure\": \"yes\" when a clue names the folder or a subject that belongs in it, as kinematics belongs in a \
    physics folder. \"maybe\" when you are guessing.";

/// Where a model thinks a file goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Guessed {
    /// The folder, one of the list.
    pub path: PathBuf,
    /// Whether the model said that the clues plainly point there.
    pub sure: bool,
    /// Why, in a few words.
    pub reason: String,
}

/// Asks the model where the file goes. `Ok(None)` when it says that no folder fits, or says something that cannot
/// be read: both mean "no guess".
///
/// Call it away from the main thread: it waits for the answer.
pub fn ask(model: &Model, clues: &Clues, folders: &[Folder]) -> Result<Option<Guessed>, http::Error> {
    let answer = model.ask(&question(clues, folders))?;
    Ok(read(&answer, folders))
}

/// The question about one file.
pub fn question(clues: &Clues, folders: &[Folder]) -> Question {
    let mut about = format!(
        "File: {}\nKind: {}, {}\n",
        clues.name,
        kind(&clues.name),
        size(clues.size)
    );
    if !clues.from.is_empty() {
        about.push_str(&format!("Downloaded from: {}\n", clues.from.join(" , ")));
    }
    if let Some(text) = &clues.text {
        about.push_str(&format!("Text at its start:\n\"\"\"\n{text}\n\"\"\"\n"));
    }
    about.push_str("\nFolders:\n");
    for (place, folder) in folders.iter().enumerate() {
        about.push_str(&format!("{}. {}", place + 1, folder.name));
        if !folder.keywords.is_empty() {
            about.push_str(&format!(" (also: {})", folder.keywords.join(", ")));
        }
        about.push('\n');
    }

    Question {
        task: TASK.to_owned(),
        about,
        // In the order of `TASK`: the model has said what the file is about, and which subject that is, before it
        // picks a folder. The subject is only a step on the way: Sift does not read it.
        fields: vec![
            ("reason", json!({ "type": "string" })),
            ("subject", json!({ "type": "string" })),
            ("folder", json!({ "type": "integer" })),
            ("sure", json!({ "type": "string", "enum": ["yes", "maybe"] })),
        ],
        most_tokens: MOST_TOKENS,
    }
}

/// What the model answered. `None` for no folder, for a folder that is not on the list, and for anything that is
/// not the answer asked for.
pub fn read(answer: &str, folders: &[Folder]) -> Option<Guessed> {
    // A server that does not hold the model to the shape may let it think aloud first, or wrap its answer.
    let answer = answer.rsplit("</think>").next()?;
    let json = answer.get(answer.find('{')?..=answer.rfind('}')?)?;
    let said: Value = serde_json::from_str(json).ok()?;

    let folder = match &said["folder"] {
        Value::Number(number) => by_number(number.as_u64()?, folders),
        // A number in quotes, or the folder's name.
        Value::String(text) => match text.trim().parse() {
            Ok(number) => by_number(number, folders),
            Err(_) => (folders.iter()).find(|folder| order::fold(&folder.name) == order::fold(text.trim())),
        },
        _ => None,
    }?;
    let reason = said["reason"].as_str().unwrap_or_default();
    // One line, with no full stop: it goes inside a sentence.
    let reason: String = (reason.split_whitespace().collect::<Vec<_>>().join(" "))
        .trim_end_matches('.')
        .chars()
        .take(REASON)
        .collect();
    Some(Guessed {
        path: folder.path.clone(),
        sure: said["sure"].as_str() == Some("yes"),
        reason,
    })
}

/// The folder with this number in the question, counted from 1.
fn by_number(number: u64, folders: &[Folder]) -> Option<&Folder> {
    folders.get(usize::try_from(number).ok()?.checked_sub(1)?)
}

/// A file's kind, by the end of its name: "PDF" for `lab.pdf`.
fn kind(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((_, end)) if !end.is_empty() && end.len() <= 5 => end.to_uppercase(),
        _ => "file".to_owned(),
    }
}

/// A size as people say it: "48 KB".
fn size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} bytes"),
        1_000..1_000_000 => format!("{} KB", bytes / 1_000),
        _ => format!("{} MB", bytes / 1_000_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders() -> Vec<Folder> {
        let folder = |name: &str, keywords: &[&str]| Folder {
            name: name.to_owned(),
            path: PathBuf::from("/school").join(name),
            keywords: keywords.iter().map(|word| (*word).to_owned()).collect(),
        };
        vec![
            folder("Chimie", &[]),
            folder("English", &["essay", "anglais"]),
            folder("Physique", &[]),
        ]
    }

    #[test]
    fn the_question_gives_the_clues_and_the_folders_with_their_numbers() {
        let clues = Clues {
            name: "scan_0042.pdf".to_owned(),
            size: 640_000,
            from: vec!["https://moodle.example/course/chimie-202/".to_owned()],
            text: None,
        };

        let question = question(&clues, &folders());

        assert_eq!(
            question.about,
            "File: scan_0042.pdf\nKind: PDF, 640 KB\nDownloaded from: https://moodle.example/course/chimie-202/\n\n\
             Folders:\n1. Chimie\n2. English (also: essay, anglais)\n3. Physique\n"
        );
        assert_eq!(question.most_tokens, 120);
        let fields: Vec<&str> = question.fields.iter().map(|(name, _)| *name).collect();
        assert_eq!(fields, ["reason", "subject", "folder", "sure"]);

        let notes = Clues {
            name: "notes".to_owned(),
            size: 12,
            from: Vec::new(),
            text: Some("La Révolution".to_owned()),
        };
        assert!(
            (super::question(&notes, &folders()).about)
                .starts_with("File: notes\nKind: file, 12 bytes\nText at its start:\n\"\"\"\nLa Révolution\n\"\"\"\n")
        );
    }

    #[test]
    fn the_answer_names_a_folder_of_the_list_or_none() {
        let folders = folders();
        let physique = PathBuf::from("/school/Physique");

        let sure = read(
            r#"{"reason": "Kinematics is a physics topic.", "folder": 3, "sure": "yes"}"#,
            &folders,
        );
        assert_eq!(
            sure,
            Some(Guessed {
                path: physique.clone(),
                sure: true,
                reason: "Kinematics is a physics topic".to_owned()
            })
        );

        // Not sure, with thinking aloud and a wrapper around the answer, and the folder by its name.
        let wrapped = "<think>Hmm {maybe}</think>\n```json\n{\"reason\": \"an essay\",\n \"folder\": \"english\", \"sure\": \"maybe\"}\n```";
        let unsure = read(wrapped, &folders).unwrap();
        assert_eq!((unsure.path, unsure.sure), (PathBuf::from("/school/English"), false));

        // No folder, a folder that is not on the list, and no answer at all.
        for none in [
            r#"{"reason": "no clue", "subject": "unknown", "folder": 0, "sure": "maybe"}"#,
            r#"{"reason": "no clue", "subject": "unknown", "folder": -1, "sure": "maybe"}"#,
            r#"{"reason": "made up", "folder": 4, "sure": "yes"}"#,
            r#"{"reason": "made up", "folder": "Histoire", "sure": "yes"}"#,
            r#"{"reason": "cut off", "fol"#,
            "I think it is Physique.",
        ] {
            assert_eq!(read(none, &folders), None, "{none}");
        }
    }
}
