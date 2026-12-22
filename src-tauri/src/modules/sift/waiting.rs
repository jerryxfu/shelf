//! The files that wait to be filed: what is in the watched folder, without what is not a finished file.
//!
//! Nothing here watches the folder: `watch.rs` does. This only looks at it once, when asked.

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
    /// When the file arrived in the folder. `None` when the system does not say.
    ///
    /// On macOS this is the system's own "date added": the moment the file was made in the folder or moved into it.
    /// Elsewhere it is when the file was made, which is the same thing for a download but not for a file moved in
    /// from another folder.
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
        // The file left since the folder was listed, as when a browser renames a download that is done.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        // An empty file is nothing to file. It may also be the place a browser keeps for a download in progress.
        if !metadata.is_file() || metadata.len() == 0 || !is_a_finished_file(&name) {
            continue;
        }
        files.push(Waiting {
            path: entry.path(),
            name,
            size: metadata.len(),
            arrived: arrived(&entry.path(), &metadata),
        });
    }
    // Newest first. Two files of the same instant go by name, so that the order is the same every time.
    files.sort_by(|a, b| b.arrived.cmp(&a.arrived).then_with(|| a.name.cmp(&b.name)));
    Ok(files)
}

/// When the file at `path` arrived in its folder. `None` when it is not there, or the system does not say.
pub fn arrived_at(path: &Path) -> Option<SystemTime> {
    arrived(path, &fs::metadata(path).ok()?)
}

/// Says that the file at `path` arrived at `moment`, as it had before Sift moved it away and back. Without this,
/// an Undo would make the file look as if it had just arrived. Does nothing where the system keeps no such date.
#[cfg(target_os = "macos")]
pub fn set_arrived(path: &Path, moment: SystemTime) {
    added::set(path, moment);
}

/// Elsewhere a file moved back keeps the date it was made, so there is nothing to put right.
#[cfg(not(target_os = "macos"))]
pub fn set_arrived(_path: &Path, _moment: SystemTime) {}

#[cfg(target_os = "macos")]
fn arrived(path: &Path, metadata: &fs::Metadata) -> Option<SystemTime> {
    added::of(path).or_else(|| metadata.created().or_else(|_| metadata.modified()).ok())
}

#[cfg(not(target_os = "macos"))]
fn arrived(_path: &Path, metadata: &fs::Metadata) -> Option<SystemTime> {
    metadata.created().or_else(|_| metadata.modified()).ok()
}

/// The "date added" macOS keeps for every file: when it was made in its folder or moved into it. Finder shows it as
/// Date Added. Rust's standard library does not give it, so the system is asked directly, with the calls named
/// `getattrlist` and `setattrlist`. No library is needed for that.
#[cfg(target_os = "macos")]
mod added {
    use std::{
        ffi::{CString, c_char, c_int, c_void},
        os::unix::ffi::OsStrExt,
        path::Path,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    /// Which facts about a file are meant. The same layout as `struct attrlist` in the system's headers:
    /// `repr(C)` tells Rust to lay the fields out as C would.
    #[repr(C)]
    struct Request {
        bitmapcount: u16,
        reserved: u16,
        commonattr: u32,
        volattr: u32,
        dirattr: u32,
        fileattr: u32,
        forkattr: u32,
    }

    impl Request {
        fn for_facts(commonattr: u32) -> Self {
            Self {
                bitmapcount: ATTR_BIT_MAP_COUNT,
                reserved: 0,
                commonattr,
                volattr: 0,
                dirattr: 0,
                fileattr: 0,
                forkattr: 0,
            }
        }
    }

    /// A moment as the system writes it: seconds and billionths of a second since 1970.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Moment {
        seconds: i64,
        nanoseconds: i64,
    }

    /// What comes back: its length, which facts were answered, then the moment. The system packs these four bytes
    /// at a time, which `packed(4)` says.
    #[repr(C, packed(4))]
    struct Answer {
        length: u32,
        answered: [u32; 5],
        moment: Moment,
    }

    const ATTR_BIT_MAP_COUNT: u16 = 5;
    const ATTR_CMN_ADDEDTIME: u32 = 0x1000_0000;
    const ATTR_CMN_RETURNED_ATTRS: u32 = 0x8000_0000;

    // Functions of the system, written in C. Rust cannot check how they are used, so every call is `unsafe`.
    unsafe extern "C" {
        fn getattrlist(
            path: *const c_char,
            request: *mut c_void,
            answer: *mut c_void,
            answer_size: usize,
            options: u32,
        ) -> c_int;

        fn setattrlist(
            path: *const c_char,
            request: *mut c_void,
            values: *mut c_void,
            values_size: usize,
            options: u32,
        ) -> c_int;
    }

    /// `None` when the system does not say: the disk keeps no such date, or the file is gone.
    pub fn of(path: &Path) -> Option<SystemTime> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut request = Request::for_facts(ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_ADDEDTIME);
        let mut answer = Answer {
            length: 0,
            answered: [0; 5],
            moment: Moment {
                seconds: 0,
                nanoseconds: 0,
            },
        };
        // SAFETY: `path` ends with a zero byte and lives until the call returns. `request` and `answer` are laid
        // out as the system expects, and the system writes at most `size_of::<Answer>()` bytes into `answer`.
        let failed = unsafe {
            getattrlist(
                path.as_ptr(),
                (&raw mut request).cast(),
                (&raw mut answer).cast(),
                size_of::<Answer>(),
                0,
            )
        } != 0;

        // Copied out first: a field of a packed value cannot be borrowed.
        let (answered, moment) = (answer.answered[0], answer.moment);
        if failed || answered & ATTR_CMN_ADDEDTIME == 0 {
            return None;
        }
        let seconds = u64::try_from(moment.seconds).ok()?;
        Some(UNIX_EPOCH + Duration::new(seconds, u32::try_from(moment.nanoseconds).ok()?))
    }

    /// Writes the date. When the system refuses, the file keeps the date it has: nothing is lost by that.
    pub fn set(path: &Path, moment: SystemTime) {
        let (Ok(path), Ok(since_1970)) = (
            CString::new(path.as_os_str().as_bytes()),
            moment.duration_since(UNIX_EPOCH),
        ) else {
            return;
        };
        let mut request = Request::for_facts(ATTR_CMN_ADDEDTIME);
        let mut moment = Moment {
            seconds: i64::try_from(since_1970.as_secs()).unwrap_or(i64::MAX),
            nanoseconds: i64::from(since_1970.subsec_nanos()),
        };
        // SAFETY: as above. The system only reads `size_of::<Moment>()` bytes from `moment`.
        unsafe {
            setattrlist(
                path.as_ptr(),
                (&raw mut request).cast(),
                (&raw mut moment).cast(),
                size_of::<Moment>(),
                0,
            );
        }
    }
}

/// Whether a file with this name is worth offering: not hidden, not one of the system's own, not a download in
/// progress. The watcher goes by it too: a change to a file that is not worth offering is not worth a look.
pub fn is_a_finished_file(name: &str) -> bool {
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

    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_a_file_moved_into_the_folder_arrived_when_it_was_moved() {
        use std::time::Duration;

        let scratch = Scratch::new("sift-date-added");
        let downloads = scratch.dir().join("Downloads");
        fs::create_dir(&downloads).unwrap();
        // Made somewhere else, a while before it lands in the folder.
        let elsewhere = scratch.file("made earlier.pdf", "x");
        let made = fs::metadata(&elsewhere).unwrap().created().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        fs::rename(&elsewhere, downloads.join("made earlier.pdf")).unwrap();

        let files = waiting(&downloads).unwrap();

        // The file still says it was made earlier, but it arrived when it was moved in.
        assert_eq!(fs::metadata(&files[0].path).unwrap().created().unwrap(), made);
        let late = files[0].arrived.unwrap().duration_since(made).unwrap();
        assert!(
            late >= Duration::from_millis(250),
            "arrived only {late:?} after it was made"
        );
        // The system answers nothing for a file that is not there.
        assert_eq!(arrived_at(&downloads.join("nothing.pdf")), None);
    }

    #[test]
    fn a_folder_that_is_not_there_is_an_error() {
        let scratch = Scratch::new("sift-no-folder");

        assert!(waiting(&scratch.dir().join("nowhere")).is_err());
    }
}
