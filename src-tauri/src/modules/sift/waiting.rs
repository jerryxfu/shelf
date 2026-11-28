//! The files that wait to be filed: what is in the watched folder, without what is not a finished file.
//!
//! Nothing here watches the folder. This only looks at it once, when asked.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::order;

/// How browsers end the name of a download that is not finished yet.
const UNFINISHED: &[&str] = &["crdownload", "part", "partial", "download", "opdownload"];

/// Files the system keeps in a folder for itself.
const SYSTEM_FILES: &[&str] = &["desktop.ini", "thumbs.db"];

/// A file that waits in the watched folder.
#[derive(Debug, PartialEq)]
pub struct Waiting {
    pub path: PathBuf,
    pub name: String,
    /// In bytes.
    pub size: u64,
    /// When the file was made, which for a download is when it arrived. `None` when the system does not say.
    pub arrived: Option<SystemTime>,
}

/// The files in `dir` that wait to be filed, newest first. It looks in `dir` itself, not in the folders inside it.
///
/// Left out: folders, hidden files, the system's own files, downloads that are not finished, and empty files.
pub fn waiting(dir: &Path) -> io::Result<Vec<Waiting>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        // A name that is not valid Unicode could not be shown, nor written in the action log.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let metadata = entry.metadata()?;
        // An empty file is nothing to file. It may also be the place a browser keeps for a download in progress.
        if !metadata.is_file() || metadata.len() == 0 || !is_a_finished_file(&name) {
            continue;
        }
        files.push(Waiting {
            path: entry.path(),
            name,
            size: metadata.len(),
            arrived: metadata.created().or_else(|_| metadata.modified()).ok(),
        });
    }
    // Newest first. Two files of the same instant go by name, so that the order is the same every time.
    files.sort_by(|a, b| b.arrived.cmp(&a.arrived).then_with(|| a.name.cmp(&b.name)));
    Ok(files)
}

/// Whether a file with this name is worth offering: not hidden, not one of the system's own, not a download in
/// progress.
fn is_a_finished_file(name: &str) -> bool {
    let name = order::fold(name);
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    !name.starts_with('.') && !SYSTEM_FILES.contains(&name.as_str()) && !UNFINISHED.contains(&extension)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    fn names(files: &[Waiting]) -> Vec<&str> {
        files.iter().map(|file| file.name.as_str()).collect()
    }

    #[test]
    fn a_finished_file_waits_with_its_details() {
        let scratch = Scratch::new("sift-waiting");
        let path = scratch.file("lab été.pdf", "the lab");

        let files = waiting(scratch.dir()).unwrap();

        assert_eq!(names(&files), ["lab été.pdf"]);
        assert_eq!(files[0].path, path);
        assert_eq!(files[0].size, 7);
        assert!(files[0].arrived.is_some());
    }

    #[test]
    fn folders_hidden_files_system_files_and_empty_files_are_left_out() {
        let scratch = Scratch::new("sift-left-out");
        scratch.file("notes.txt", "x");
        scratch.file(".DS_Store", "x");
        scratch.file("desktop.ini", "x");
        scratch.file("Thumbs.db", "x");
        scratch.file("empty.pdf", "");
        fs::create_dir(scratch.dir().join("a folder")).unwrap();
        // Not looked into: only the watched folder itself counts.
        scratch.file("a folder/inside.txt", "x");

        assert_eq!(names(&waiting(scratch.dir()).unwrap()), ["notes.txt"]);
    }

    #[test]
    fn a_download_in_progress_is_left_out_whatever_the_browser() {
        let scratch = Scratch::new("sift-unfinished");
        scratch.file("done.pdf", "x");
        for unfinished in [
            "lecture.pdf.crdownload",
            "Unconfirmed 482913.crdownload",
            "lecture.pdf.part",
            "lecture.pdf.PARTIAL",
            "lecture.pdf.download",
            "lecture.pdf.opdownload",
        ] {
            scratch.file(unfinished, "half of it");
        }

        assert_eq!(names(&waiting(scratch.dir()).unwrap()), ["done.pdf"]);
        // Only the end of the name counts.
        assert!(is_a_finished_file("part 2.pdf"));
        assert!(is_a_finished_file("download"));
    }

    #[test]
    fn a_folder_that_is_not_there_is_an_error() {
        let scratch = Scratch::new("sift-no-folder");

        assert!(waiting(&scratch.dir().join("nowhere")).is_err());
    }
}
