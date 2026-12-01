//! Which folders come first for a file: the ones whose name is found in the file's name.
//!
//! This reads names only, never what is in a file, and it never files anything: it only changes the order in which
//! the folders are offered, and says which of them the file names. Case and accents do not count, so `Physique` is
//! found in `physique - labo 3.pdf`, and `Francais` in `Français_devoir.docx`.
//!
//! A folder's name is found **whole** when it is in the file's name word for word, as `Physique` in
//! `Physique - labo 3.pdf`. A capital inside a word starts a new word, so `PhysiqueLabo3.pdf` has it too.
//!
//! Short of that, one word of the file's name can stand for a folder named with one word. There are two signs:
//!
//! - **the same start**: the word and the name have the same first 4 letters, as `physics` and `Physique`;
//! - **letters in order**: the word has 3 letters or more, all of them in the name, in the same order and from the
//!   same first letter, as `phy` or `chm`.
//!
//! With both signs the file names the folder: `phys`, `physq`. With one, the folder only moves towards the front.
//! Apart from the signs, **one slip** in a name of 6 letters or more still names the folder: a letter missing, one
//! too many, a wrong one, or two swapped, as `phsyique` or `physiques`.
//!
//! Nothing here is about one language or one kind of folder. A folder name of 4 letters or fewer, such as `TOK`, is
//! only ever named whole, because no shorter word can show both signs: `tokyo.pdf` does not name it.
//!
//! A folder can also have keywords. One of them found whole in the file's name names the folder, as its own name
//! would. A keyword is never looked for in a looser way.

use std::path::PathBuf;

use serde::Serialize;

use super::folders::Folder;

/// A folder offered for a file.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    /// The name on the folder's button.
    pub name: String,
    /// The folder itself. The page gives it back to say which one was clicked.
    pub path: PathBuf,
    /// The folder's place in the list of all the folders, from 0. Its colour goes by it, so a folder keeps its
    /// colour from file to file.
    pub place: usize,
    /// Whether the file's name names the folder: whole, by a word that stands for it, or by a keyword.
    pub named: bool,
    /// Whether it names it whole, or by a keyword: the surest way. Not sent to the page (`skip`), which has no use
    /// for it.
    #[serde(skip)]
    pub whole: bool,
    /// What a model said, when it guessed this folder for the file. Left out of what the page gets when it did not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<Said>,
}

/// What a model said about the folder it guessed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said {
    /// Whether it said that the clues plainly point to the folder.
    pub sure: bool,
    /// Why, in a few words.
    pub reason: String,
}

/// How well a folder's name is found in a file's name. `Ord` puts them in the order written here, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    Nothing,
    /// One sign: enough to offer the folder first, not to say that the file names it.
    Near,
    /// Both signs, or one slip: the file names the folder.
    StoodFor,
    Whole,
}

/// How many first letters a word and a folder's name must share for "the same start".
const START: usize = 4;
/// The fewest letters of a word that counts for "letters in order".
const IN_ORDER_FROM: usize = 3;
/// The fewest letters of a folder's name in which one slip is forgiven.
const SLIP_FROM: usize = 6;

/// The folders in the order to offer them for the file called `file_name`: the best found first. Folders found
/// equally well keep the order given.
pub fn choices(folders: &[Folder], file_name: &str) -> Vec<Choice> {
    // Read twice: as written, and with each capital inside a word starting a new one. `ToK` is one word in the
    // first reading, `PhysiqueLabo` two in the second.
    let readings = [words(file_name), words(&split_at_capitals(file_name))];
    let mut found: Vec<(Found, usize, &Folder)> = folders
        .iter()
        .enumerate()
        .map(|(place, folder)| {
            let best = readings.iter().map(|file| find_folder(file, folder)).max();
            (best.unwrap_or(Found::Nothing), place, folder)
        })
        .collect();
    // This sort keeps the order of the ones that compare equal. `Reverse` puts the best first.
    found.sort_by_key(|(found, ..)| std::cmp::Reverse(*found));
    found
        .into_iter()
        .map(|(found, place, folder)| Choice {
            name: folder.name.clone(),
            path: folder.path.clone(),
            place,
            named: found >= Found::StoodFor,
            whole: found == Found::Whole,
            model: None,
        })
        .collect()
}

/// How well a folder is found in a file's name: by its name, or by one of its keywords, whole.
fn find_folder(file: &[String], folder: &Folder) -> Found {
    if folder.keywords.iter().any(|keyword| contains(file, &words(keyword))) {
        return Found::Whole;
    }
    find(file, &words(&folder.name))
}

/// How well the words of a folder's name are found among the words of a file's name.
fn find(file: &[String], folder: &[String]) -> Found {
    if contains(file, folder) {
        return Found::Whole;
    }
    // The looser ways are for a folder named with one word.
    let [folder] = folder else {
        return Found::Nothing;
    };
    file.iter()
        .map(|word| find_in_word(word, folder))
        .max()
        .unwrap_or(Found::Nothing)
}

/// How well one word of a file's name stands for a folder's name that it is not.
fn find_in_word(word: &str, folder: &str) -> Found {
    let word: Vec<char> = word.chars().collect();
    let folder: Vec<char> = folder.chars().collect();
    // Every looser way needs a word made of letters, with the right first letter.
    if word.first() != folder.first() || !word.iter().all(|letter| letter.is_alphabetic()) {
        return Found::Nothing;
    }

    let same_start = word.iter().zip(&folder).take_while(|(a, b)| a == b).count() >= START;
    // `any` goes on from where it stopped, so each letter is looked for after the one before it.
    let mut rest = folder.iter();
    let in_order = word.len() >= IN_ORDER_FROM && word.iter().all(|letter| rest.any(|other| other == letter));

    if (same_start && in_order) || (folder.len() >= SLIP_FROM && one_slip(&word, &folder)) {
        Found::StoodFor
    } else if same_start || in_order {
        Found::Near
    } else {
        Found::Nothing
    }
}

/// Whether two words are one slip apart: a letter missing, one too many, a wrong one, or two next to each other
/// swapped.
fn one_slip(a: &[char], b: &[char]) -> bool {
    // What is left of each once the start and the end they share are taken off.
    let start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    let end = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    match (&a[..a.len() - end], &b[..b.len() - end]) {
        ([], [_]) | ([_], []) | ([_], [_]) => true,
        ([first, second], [third, fourth]) => first == fourth && second == third,
        _ => false,
    }
}

/// Whether the words of `folder` are in `file`, next to each other and in the same order.
fn contains(file: &[String], folder: &[String]) -> bool {
    !folder.is_empty() && file.windows(folder.len()).any(|run| run == folder)
}

/// The words of a name, in small letters without accents. Letters make a word and so do digits. Anything else
/// separates words: `Physique2_labo.PDF` gives `physique`, `2`, `labo`, `pdf`.
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_digits = false;

    for c in fold(name).chars() {
        let digit = c.is_numeric();
        let letter = c.is_alphabetic();
        // The word ends at anything that is not a letter or a digit, and where letters turn into digits.
        if !word.is_empty() && (!(letter || digit) || digit != in_digits) {
            // `take` hands over the word and leaves an empty one in its place.
            words.push(std::mem::take(&mut word));
        }
        if letter || digit {
            in_digits = digit;
            word.push(c);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The name with a space before each capital that follows a small letter: `PhysiqueLabo` gives `Physique Labo`.
fn split_at_capitals(name: &str) -> String {
    let mut split = String::with_capacity(name.len() + 4);
    let mut after_small = false;
    for c in name.chars() {
        if after_small && c.is_uppercase() {
            split.push(' ');
        }
        // An accent stored as a mark of its own belongs to the letter before it.
        if !matches!(c, '\u{0300}'..='\u{036f}') {
            after_small = c.is_lowercase();
        }
        split.push(c);
    }
    split
}

/// A name in small letters without accents, to compare and to sort: `Éthique` gives `ethique`.
pub fn fold(name: &str) -> String {
    let mut folded = String::with_capacity(name.len());
    for c in name.chars().flat_map(char::to_lowercase) {
        match c {
            // An accent stored as a mark of its own after the letter. macOS often writes names that way.
            '\u{0300}'..='\u{036f}' => {}
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => folded.push('a'),
            'ç' => folded.push('c'),
            'è' | 'é' | 'ê' | 'ë' => folded.push('e'),
            'ì' | 'í' | 'î' | 'ï' => folded.push('i'),
            'ñ' => folded.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => folded.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => folded.push('u'),
            'ý' | 'ÿ' => folded.push('y'),
            'œ' => folded.push_str("oe"),
            'æ' => folded.push_str("ae"),
            other => folded.push(other),
        }
    }
    folded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, keywords: &[&str]) -> Folder {
        Folder {
            name: name.to_owned(),
            path: PathBuf::from("/folders").join(name),
            keywords: keywords.iter().map(|word| (*word).to_owned()).collect(),
        }
    }

    fn folders(names: &[&str]) -> Vec<Folder> {
        names.iter().map(|name| folder(name, &[])).collect()
    }

    fn offered(folders: &[Folder], file_name: &str) -> Vec<(String, bool)> {
        choices(folders, file_name)
            .into_iter()
            .map(|choice| (choice.name, choice.named))
            .collect()
    }

    /// The folders named in the file's name, in the order they are offered.
    fn named(folders: &[Folder], file_name: &str) -> Vec<String> {
        choices(folders, file_name)
            .into_iter()
            .filter(|choice| choice.named)
            .map(|choice| choice.name)
            .collect()
    }

    #[test]
    fn a_folder_named_in_the_file_comes_first_and_the_others_keep_their_order() {
        let folders = folders(&["Chimie", "English", "Physique", "TOK"]);

        assert_eq!(
            offered(&folders, "Physique - labo 3.pdf"),
            [
                ("Physique".to_owned(), true),
                ("Chimie".to_owned(), false),
                ("English".to_owned(), false),
                ("TOK".to_owned(), false),
            ]
        );
    }

    #[test]
    fn a_choice_says_which_folder_it_is_and_its_place_in_the_list() {
        let folders = folders(&["Chimie", "English", "Physique"]);

        let first = &choices(&folders, "Physique - labo 3.pdf")[0];

        assert_eq!(first.path, PathBuf::from("/folders/Physique"));
        // Its place in the list, not in the order offered for this file.
        assert_eq!(first.place, 2);
    }

    #[test]
    fn a_keyword_names_its_folder_when_it_is_there_whole() {
        let folders = [
            folder("Chimie", &[]),
            folder("Taxes", &["invoice", "avis de cotisation"]),
            folder("Lab", &["stage"]),
        ];

        assert_eq!(named(&folders, "Invoice_2291.pdf"), ["Taxes"]);
        assert_eq!(named(&folders, "Avis de cotisation 2026.pdf"), ["Taxes"]);
        assert_eq!(named(&folders, "rapport-stage.docx"), ["Lab"]);
        // Never by a short form, and never inside a longer word.
        assert_eq!(named(&folders, "invo_2291.pdf"), [] as [&str; 0]);
        assert_eq!(named(&folders, "backstage.pdf"), [] as [&str; 0]);
        // Its own name still counts.
        assert_eq!(named(&folders, "taxes.pdf"), ["Taxes"]);
    }

    #[test]
    fn with_no_folder_named_the_order_does_not_change() {
        let folders = folders(&["Chimie", "English", "Physique"]);

        assert_eq!(
            offered(&folders, "scan_0042.pdf"),
            [
                ("Chimie".to_owned(), false),
                ("English".to_owned(), false),
                ("Physique".to_owned(), false),
            ]
        );
    }

    #[test]
    fn case_and_accents_do_not_count() {
        let folders = folders(&["Francais", "Éthique", "physique"]);

        assert_eq!(named(&folders, "Français_devoir 2.docx"), ["Francais"]);
        assert_eq!(named(&folders, "ETHIQUE-notes.txt"), ["Éthique"]);
        assert_eq!(named(&folders, "PHYSIQUE.pdf"), ["physique"]);
        // The accent as a mark of its own after the letter, as macOS writes it.
        assert_eq!(named(&folders, "Franc\u{0327}ais.pdf"), ["Francais"]);
        assert_eq!(named(&folders, "e\u{0301}thique.pdf"), ["Éthique"]);
    }

    #[test]
    fn a_word_with_both_signs_names_the_folder_and_one_sign_only_moves_it_up() {
        let folders = folders(&["Chimie", "English", "Physique", "TOK"]);

        // The same first 4 letters, and every letter in the name in order.
        assert_eq!(named(&folders, "phys_labo3.pdf"), ["Physique"]);
        assert_eq!(named(&folders, "physq notes.pdf"), ["Physique"]);
        assert_eq!(named(&folders, "englsh hw.pdf"), ["English"]);
        // One sign is too loose to say that the file names the folder, but enough to offer it first: the same
        // start alone, then letters in order alone.
        for file in ["physics notes.pdf", "phy tp.pdf"] {
            let offered = offered(&folders, file);
            assert_eq!(offered[0], ("Physique".to_owned(), false), "{file}");
            assert_eq!(offered[1], ("Chimie".to_owned(), false), "{file}");
        }
        assert_eq!(named(&folders, "chimney.pdf"), [] as [&str; 0]);
        // A whole word beats a word that stands for one, and a choice says which it was.
        let both = choices(&folders, "chim et physique.pdf");
        assert_eq!((both[0].name.as_str(), both[0].whole), ("Physique", true));
        assert_eq!(
            (both[1].name.as_str(), both[1].named, both[1].whole),
            ("Chimie", true, false)
        );
    }

    #[test]
    fn one_slip_in_a_name_of_six_letters_or_more_still_names_the_folder() {
        let folders = folders(&["Chimie", "Français", "Maths", "Physique"]);

        // Two letters swapped, one too many, one missing, a wrong one.
        assert_eq!(named(&folders, "phsyique labo.pdf"), ["Physique"]);
        assert_eq!(named(&folders, "francaise_dictee.docx"), ["Français"]);
        assert_eq!(named(&folders, "chmie.pdf"), ["Chimie"]);
        assert_eq!(named(&folders, "phisique.pdf"), ["Physique"]);
        // Not two slips, not on the first letter, and not in a short name.
        assert_eq!(named(&folders, "phisiqe.pdf"), [] as [&str; 0]);
        assert_eq!(named(&folders, "thimie.pdf"), [] as [&str; 0]);
        assert_eq!(named(&folders, "mats.pdf"), [] as [&str; 0]);
    }

    #[test]
    fn a_capital_inside_a_word_starts_a_new_word() {
        let folders = folders(&["Mise en forme", "Physique", "TOK"]);

        assert_eq!(named(&folders, "PhysiqueLabo3.pdf"), ["Physique"]);
        assert_eq!(named(&folders, "MiseEnForme_tp2.docx"), ["Mise en forme"]);
        // The name as written still counts.
        assert_eq!(named(&folders, "ToK-essay.docx"), ["TOK"]);
    }

    #[test]
    fn a_short_folder_name_is_only_found_whole() {
        let folders = folders(&["TOK", "Math", "Art"]);

        assert_eq!(named(&folders, "ToK-essay.docx"), ["TOK"]);
        assert_eq!(named(&folders, "tokyo.pdf"), [] as [&str; 0]);
        assert_eq!(named(&folders, "Mathematics.pdf"), [] as [&str; 0]);
        assert_eq!(named(&folders, "chart.pdf"), [] as [&str; 0]);
        // A number stuck to the name still leaves the word whole.
        assert_eq!(named(&folders, "math2_devoir.pdf"), ["Math"]);
    }

    #[test]
    fn a_folder_name_of_several_words_must_be_there_in_full_and_in_order() {
        let folders = folders(&["Mise en forme", "Histoire de l'art"]);

        assert_eq!(named(&folders, "mise_en_forme_tp2.docx"), ["Mise en forme"]);
        assert_eq!(named(&folders, "Histoire de l'art - plan.pdf"), ["Histoire de l'art"]);
        assert_eq!(named(&folders, "forme en mise.docx"), [] as [&str; 0]);
        assert_eq!(named(&folders, "mise en page.docx"), [] as [&str; 0]);
    }

    #[test]
    fn two_folders_named_both_come_first() {
        let folders = folders(&["Chimie", "English", "Physique"]);

        assert_eq!(named(&folders, "physique et chimie.pdf"), ["Chimie", "Physique"]);
    }

    #[test]
    fn a_name_is_cut_into_words_at_anything_that_is_not_a_letter_or_a_digit() {
        assert_eq!(words("Physique2_labo.PDF"), ["physique", "2", "labo", "pdf"]);
        assert_eq!(words("  --  "), [] as [&str; 0]);
        assert_eq!(words("Œuvre d'été"), ["oeuvre", "d", "ete"]);
    }
}
