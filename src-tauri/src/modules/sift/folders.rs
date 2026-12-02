//! The folders Sift files into.
//!
//! The settings hold a list. A line of it is either one folder, or a folder whose folders are all filed into. Those
//! are read from the disk each time, so a folder made a minute ago is offered, and one that is gone is not.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{config::Source, order};

/// One folder a file can be filed into. `Hash` lets a whole list of them be told from another by one number.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct Folder {
    /// The name on its button.
    pub name: String,
    pub path: PathBuf,
    /// Words that name it, on top of its name.
    pub keywords: Vec<String>,
}

/// The folders to offer, and what went wrong with each line of the list that could not be used.
#[derive(Debug)]
pub struct Offered {
    /// In the order of the list. The folders found inside one are in alphabetical order.
    pub folders: Vec<Folder>,
    /// One per line of the list, in its order: why the line could not be used, or `None` when it could. The other
    /// lines are still offered.
    pub problems: Vec<Option<io::Error>>,
}

/// Reads the list from the disk now.
///
/// A folder that two lines give is offered once, at the place of the first. A line that names it alone is the one
/// that says what it is called and which words name it: that is how one folder among those found inside another
/// gets keywords.
pub fn offered(sources: &[Source]) -> Offered {
    let mut folders: Vec<Folder> = Vec::new();
    let mut problems = Vec::with_capacity(sources.len());
    // Puts a folder in the list, or finds it there. Gives its place.
    let place = |folders: &mut Vec<Folder>, folder: Folder| {
        if let Some(place) = folders.iter().position(|other| other.path == folder.path) {
            return place;
        }
        folders.push(folder);
        folders.len() - 1
    };

    for source in sources {
        let problem = if source.inside {
            match folders_in(&source.path) {
                Ok(names) => {
                    for name in names {
                        let folder = Folder {
                            path: source.path.join(&name),
                            name,
                            keywords: Vec::new(),
                        };
                        place(&mut folders, folder);
                    }
                    None
                }
                Err(error) => Some(error),
            }
        } else if source.path.is_dir() {
            let folder = Folder {
                name: name_of(source),
                path: source.path.clone(),
                keywords: source.keywords.clone(),
            };
            let place = place(&mut folders, folder.clone());
            folders[place] = folder;
            None
        } else {
            Some(io::Error::from(io::ErrorKind::NotFound))
        };
        problems.push(problem);
    }
    Offered { folders, problems }
}

/// What a folder named alone is called: the name the list gives it, or else its own.
fn name_of(source: &Source) -> String {
    if !source.name.is_empty() {
        return source.name.clone();
    }
    let own = source.path.file_name().unwrap_or(source.path.as_os_str());
    own.to_string_lossy().into_owned()
}

/// The names of the folders in `dir`, in alphabetical order whatever their case and accents. Files and hidden
/// folders are left out.
fn folders_in(dir: &Path) -> io::Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        // A name that is not valid Unicode could not be shown, nor written in the action log.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.starts_with('.') && entry.path().is_dir() {
            names.push(name);
        }
    }
    names.sort_by_cached_key(|name| order::fold(name));
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    fn inside(path: PathBuf) -> Source {
        Source {
            path,
            inside: true,
            name: String::new(),
            keywords: Vec::new(),
        }
    }

    fn alone(path: PathBuf, name: &str, keywords: &[&str]) -> Source {
        Source {
            path,
            inside: false,
            name: name.to_owned(),
            keywords: keywords.iter().map(|word| (*word).to_owned()).collect(),
        }
    }

    fn names(offered: &Offered) -> Vec<&str> {
        offered.folders.iter().map(|folder| folder.name.as_str()).collect()
    }

    #[test]
    fn the_folders_follow_the_list_and_the_ones_inside_a_folder_are_in_alphabetical_order() {
        let scratch = Scratch::new("sift-folders");
        let term = scratch.dir().join("Autumn");
        for course in ["physique", "Éthique", "English", "Chimie", ".hidden"] {
            fs::create_dir_all(term.join(course)).unwrap();
        }
        // A file next to the folders is not one of them.
        scratch.file("Autumn/horaire.pdf", "x");
        let taxes = scratch.dir().join("Taxes 2026");
        fs::create_dir_all(&taxes).unwrap();
        fs::create_dir_all(scratch.dir().join("Receipts")).unwrap();

        let offered = offered(&[
            alone(scratch.dir().join("Receipts"), "", &[]),
            inside(term.clone()),
            alone(taxes.clone(), "Taxes", &["invoice"]),
        ]);

        assert!(offered.problems.iter().all(Option::is_none));
        assert_eq!(
            names(&offered),
            ["Receipts", "Chimie", "English", "Éthique", "physique", "Taxes"]
        );
        assert_eq!(offered.folders[1].path, term.join("Chimie"));
        assert_eq!(
            offered.folders[5],
            Folder {
                name: "Taxes".into(),
                path: taxes,
                keywords: vec!["invoice".into()],
            }
        );
    }

    #[test]
    fn a_folder_named_alone_and_found_inside_another_is_offered_once_with_its_keywords() {
        let scratch = Scratch::new("sift-folders-twice");
        let term = scratch.dir().join("Autumn");
        for course in ["Chimie", "Mise en forme", "Physique"] {
            fs::create_dir_all(term.join(course)).unwrap();
        }

        let offered = offered(&[inside(term.clone()), alone(term.join("Mise en forme"), "", &["mef"])]);

        // It keeps the place it had, so the others keep theirs, and their colours.
        assert_eq!(names(&offered), ["Chimie", "Mise en forme", "Physique"]);
        assert_eq!(offered.folders[1].keywords, ["mef"]);
    }

    #[test]
    fn a_line_whose_folder_is_gone_is_passed_over() {
        let scratch = Scratch::new("sift-folders-gone");
        let taxes = scratch.dir().join("Taxes 2026");
        fs::create_dir_all(&taxes).unwrap();
        let gone = scratch.dir().join("nowhere");

        let offered = offered(&[
            inside(gone),
            alone(taxes, "", &[]),
            alone(scratch.dir().join("nowhere either"), "", &[]),
        ]);

        assert_eq!(names(&offered), ["Taxes 2026"]);
        // Each line says for itself whether it could be used: the settings window marks the ones that could not.
        let kinds: Vec<_> = offered
            .problems
            .iter()
            .map(|problem| problem.as_ref().map(io::Error::kind))
            .collect();
        assert_eq!(
            kinds,
            [Some(io::ErrorKind::NotFound), None, Some(io::ErrorKind::NotFound)]
        );
    }

    /// Reads a real folder, so it only runs when asked for, with a folder that holds the folders to file into:
    /// `SHELF_TEST_FOLDER=/path/to/folder cargo test -- --ignored a_real_folder --nocapture`
    #[test]
    #[ignore = "needs SHELF_TEST_FOLDER, a folder that holds the folders to file into"]
    fn a_real_folder() {
        let folder = PathBuf::from(std::env::var_os("SHELF_TEST_FOLDER").expect("SHELF_TEST_FOLDER is not set"));

        let offered = offered(&[inside(folder)]);

        println!("{:?}", names(&offered));
        assert!(offered.problems[0].is_none(), "{:?}", offered.problems);
    }
}
