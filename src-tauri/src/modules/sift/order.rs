//! Which folders come first for a file: the ones whose name is found in the file's name.
//!
//! This reads names only, never what is in a file, and it never files anything: it only changes the order in which
//! the folders are offered, and says which of them the file names. Case and accents do not count, so `Physique` is
//! found in `physique - labo 3.pdf`, and `Francais` in `Français_devoir.docx`.
//!
//! A folder's name can be found in three ways, from the surest to the weakest:
//!
//! - **whole**: word for word, as `Physique` in `Physique - labo 3.pdf`;
//! - **a short form**: a word of the file's name, of 4 letters or more, that starts the folder's name, as `phys` or
//!   `chim`;
//! - **letters in order**: a word of 3 letters or more whose letters are all in the folder's name, in the same order
//!   and from the same first letter, as `physq` or `phy`.
//!
//! The first two count as the file naming the folder. The third only moves the folder towards the front. A folder
//! name of 3 letters or fewer, such as `TOK`, is only ever found whole: `tokyo.pdf` does not name it.
//!
//! A folder can also have keywords. One of them found whole in the file's name names the folder, as its own name
//! would. A keyword is never looked for by a short form.

use std::path::PathBuf;

use serde::Serialize;

use super::folders::Folder;

/// A folder offered for a file.
#[derive(Debug, PartialEq, Serialize)]
pub struct Choice {
    /// The name on the folder's button.
    pub name: String,
    /// The folder itself. The page gives it back to say which one was clicked.
    pub path: PathBuf,
    /// The folder's place in the list of all the folders, from 0. Its colour goes by it, so a folder keeps its
    /// colour from file to file.
    pub place: usize,
    /// Whether the file's name names the folder: whole, by a short form, or by a keyword.
    pub named: bool,
}

/// How well a folder's name is found in a file's name. `Ord` puts them in the order written here, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    Nothing,
    LettersInOrder,
    ShortForm,
    Whole,
}

/// The folders in the order to offer them for the file called `file_name`: the best found first. Folders found
/// equally well keep the order given.
pub fn choices(folders: &[Folder], file_name: &str) -> Vec<Choice> {
    let file = words(file_name);
    let mut found: Vec<(Found, usize, &Folder)> = folders
        .iter()
        .enumerate()
        .map(|(place, folder)| (find_folder(&file, folder), place, folder))
        .collect();
    // This sort keeps the order of the ones that compare equal. `Reverse` puts the best first.
    found.sort_by_key(|(found, ..)| std::cmp::Reverse(*found));
    found
        .into_iter()
        .map(|(found, place, folder)| Choice {
            name: folder.name.clone(),
            path: folder.path.clone(),
            place,
            named: found >= Found::ShortForm,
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

/// Whether one word of a file's name stands for a folder's name without being all of it.
fn find_in_word(word: &str, folder: &str) -> Found {
    let letters = word.chars().count();
    if letters >= folder.chars().count() || !word.chars().all(char::is_alphabetic) {
        return Found::Nothing;
    }
    if letters >= 4 && folder.starts_with(word) {
        return Found::ShortForm;
    }
    // `any` goes on from where it stopped, so each letter is looked for after the one before it.
    let mut rest = folder.chars();
    let in_order = word.chars().all(|letter| rest.any(|other| other == letter));
    if letters >= 3 && in_order && word.chars().next() == folder.chars().next() {
        Found::LettersInOrder
    } else {
        Found::Nothing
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
    fn a_short_form_names_the_folder_and_letters_in_order_only_move_it_up() {
        let folders = folders(&["Chimie", "English", "Physique", "TOK"]);

        assert_eq!(named(&folders, "phys_labo3.pdf"), ["Physique"]);
        assert_eq!(named(&folders, "chim-devoir.pdf"), ["Chimie"]);
        // Too loose to say that the file names the folder, but enough to offer it first.
        let offered = offered(&folders, "physq notes.pdf");
        assert_eq!(offered[0], ("Physique".to_owned(), false));
        assert_eq!(offered[1], ("Chimie".to_owned(), false));
        // A whole word beats a short form.
        assert_eq!(named(&folders, "chim et physique.pdf"), ["Physique", "Chimie"]);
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
