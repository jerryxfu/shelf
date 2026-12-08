//! The files open in an Office app: which app is in front, what it answers when asked, and where each answer is on
//! this Mac. For the button at the bottom of the shelf, "Add all open in PowerPoint". macOS only.
//!
//! Plain Rust, with no Tauri. Three steps:
//!
//! 1. [`in_front`] says whether PowerPoint, Word or Excel is the app in front. macOS tells that to any app, with
//!    no permission.
//! 2. [`ask`] asks that app for the full name of every open file, with a few lines of AppleScript run by the
//!    system's own `osascript`. The first time, macOS asks the person whether Shelf may control that app.
//! 3. [`place`] turns one answer into a file. For a file on the Mac the answer is its path. For a file in OneDrive
//!    it is a web address, whose end is the path inside the OneDrive folder on the Mac:
//!
//! ```text
//! https://d.docs.live.net/<account>/<path>                                  personal
//! https://<school>-my.sharepoint.com/personal/<user>/Documents/<path>       school or work
//! ```
//!
//! The OneDrive folders of a Mac are in `~/Library/CloudStorage`, named `OneDrive-Personal` or
//! `OneDrive-<name of the school>`.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// How long an app may take to answer. The first time, the person reads macOS's question in that time.
const LIMIT: Duration = Duration::from_secs(30);

/// An app that can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    PowerPoint,
    Word,
    Excel,
}

impl App {
    const ALL: [Self; 3] = [Self::PowerPoint, Self::Word, Self::Excel];

    /// Its name on the button and in a line.
    pub fn name(self) -> &'static str {
        match self {
            Self::PowerPoint => "PowerPoint",
            Self::Word => "Word",
            Self::Excel => "Excel",
        }
    }

    /// The app of this name, as the page gives it back at a click.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|app| app.name() == name)
    }

    /// The name macOS knows the app by, whatever language its own name is shown in.
    fn id(self) -> &'static str {
        match self {
            Self::PowerPoint => "com.microsoft.Powerpoint",
            Self::Word => "com.microsoft.Word",
            Self::Excel => "com.microsoft.Excel",
        }
    }

    /// What the app calls an open file, in its AppleScript dictionary.
    fn file(self) -> &'static str {
        match self {
            Self::PowerPoint => "presentation",
            Self::Word => "document",
            Self::Excel => "workbook",
        }
    }

    /// The AppleScript that asks: the full name of every open file, one per line.
    ///
    /// An app that is not running is not asked: `tell` would start it. The list is kept under `openFiles`, a name
    /// none of the three dictionaries has: `found`, for one, is a word of Word's.
    ///
    /// Only PowerPoint's line was run by hand, for one file. Word's and Excel's are written from their
    /// dictionaries (`sdef`).
    pub fn script(self) -> String {
        let (id, file) = (self.id(), self.file());
        format!(
            "if application id \"{id}\" is running then\n\
             tell application id \"{id}\" to set openFiles to full name of every {file}\n\
             set AppleScript's text item delimiters to linefeed\n\
             return openFiles as text\n\
             end if"
        )
    }
}

/// Why an app gave no answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The person said no to macOS's question, now or before.
    NoPermission,
    /// No answer within the time limit.
    Slow,
    /// Anything else, such as an app that has no such command.
    Failed,
}

/// The Office app in front, if one is.
///
/// The panel never brings Shelf to the front, even once it has the keyboard for a group's name, so the app the
/// person works in is still the one in front while the panel is clicked.
#[cfg(target_os = "macos")]
pub fn in_front() -> Option<App> {
    #[cfg(feature = "dev-control")]
    if let Some(app) = stand_in::front() {
        return Some(app);
    }
    let id = mac::front_id()?;
    App::ALL.into_iter().find(|app| app.id() == id)
}

/// On Windows no app is asked, so none counts as in front and the button never shows.
#[cfg(not(target_os = "macos"))]
pub fn in_front() -> Option<App> {
    None
}

/// Has `heard` called each time another app comes to the front, until Shelf quits. Call it on the main thread.
#[cfg(target_os = "macos")]
pub fn watch(heard: impl Fn() + 'static) {
    mac::watch(heard);
}

#[cfg(not(target_os = "macos"))]
pub fn watch(_heard: impl Fn() + 'static) {}

/// For the test aid: the news macOS sends when an app comes to the front, sent by Shelf itself. Call it on the
/// main thread.
#[cfg(all(target_os = "macos", feature = "dev-control"))]
pub fn news() {
    mac::news();
}

/// Asks an app which files are open. Each answer is one file's full name: a path, a web address, or for a file
/// never saved its name alone. It waits for the answer, so call it away from the main thread.
///
/// The test build never asks a real app: it runs the script it was given with `office-answer`, which names none.
pub fn ask(app: App) -> Result<Vec<String>, Refused> {
    #[cfg(feature = "dev-control")]
    let (script, limit) = {
        let _ = app;
        stand_in::script()
    };
    #[cfg(not(feature = "dev-control"))]
    let (script, limit) = (app.script(), LIMIT);

    let said = run(&script, limit)?;
    Ok(said
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Runs an AppleScript with the system's `osascript` and gives what it printed. A script that is still running
/// after `limit` is ended: an app that hangs must not keep Shelf waiting.
fn run(script: &str, limit: Duration) -> Result<String, Refused> {
    let mut child = Command::new("osascript")
        .args(["-e", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Refused::Failed)?;

    // What it prints is read on threads of their own, as it comes: a program that fills its pipe waits for a reader.
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut text = String::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_string(&mut text);
            }
            text
        })
    };
    let said = reader(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let complained = reader(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));

    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(40)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Refused::Slow);
            }
            Err(_) => return Err(Refused::Failed),
        }
    };
    let (said, complained) = (said.join().unwrap_or_default(), complained.join().unwrap_or_default());
    if status.success() {
        Ok(said)
    } else if complained.contains("(-1743)") {
        // The number macOS gives for "not authorized to send Apple events".
        Err(Refused::NoPermission)
    } else {
        eprintln!("osascript: {}", complained.trim());
        Err(Refused::Failed)
    }
}

/// Where one answer of an app is on this Mac.
#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    /// The file is there.
    Found(PathBuf),
    /// It is not: the file's name, for "Could not find".
    Missing(String),
    /// A file never saved has no place.
    Unsaved,
}

/// Turns one answer into a file. `cloud` is the folder the OneDrive folders are in: `~/Library/CloudStorage`.
///
/// - A path is taken as it is.
/// - A OneDrive web address is looked for in each OneDrive folder of `cloud`.
/// - Any other address is not a file on this Mac.
/// - A name alone is a file never saved.
pub fn place(answer: &str, cloud: &Path) -> Place {
    let answer = answer.trim();
    if answer.starts_with('/') {
        return found_or_missing(PathBuf::from(answer), answer);
    }
    if answer.contains("://") {
        let found = inside_one_drive(answer).and_then(|(inside, personal)| find(cloud, &inside, personal));
        return match found {
            Some(file) => Place::Found(file),
            None => Place::Missing(name_in(answer)),
        };
    }
    // Word's dictionary says it answers "in HFS path style", the old Mac way: `Macintosh HD:Users:sam:essay.docx`.
    // Not seen, and Word may well answer as PowerPoint does. A disk is also at `/Volumes/<its name>`.
    if answer.contains(':') {
        let path = Path::new("/Volumes").join(answer.replace(':', "/"));
        return found_or_missing(path, answer);
    }
    Place::Unsaved
}

fn found_or_missing(path: PathBuf, answer: &str) -> Place {
    if path.exists() {
        Place::Found(path)
    } else {
        let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
        Place::Missing(name.unwrap_or_else(|| answer.to_owned()))
    }
}

/// The path inside OneDrive that a web address names, as the names of its folders and of the file, and whether it
/// is the personal OneDrive. `None` for an address of another shape.
fn inside_one_drive(address: &str) -> Option<(Vec<String>, bool)> {
    let rest = address.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/')?;
    // What follows a `?` or a `#` is not part of the path. One that is part of a name is written `%3F` or `%23`.
    let path = path.split(['?', '#']).next()?;
    let parts = path.split('/').filter(|part| !part.is_empty());
    let parts: Vec<String> = parts.map(decode).collect::<Option<_>>()?;
    // A name cannot hold a `/`, and `..` would lead out of the OneDrive folder.
    if parts
        .iter()
        .any(|part| part == "." || part == ".." || part.contains('/'))
    {
        return None;
    }

    let host = host.to_ascii_lowercase();
    let (inside, personal) = if host == "d.docs.live.net" {
        // The first part is the account.
        (parts.get(1..)?, true)
    } else if host.ends_with("-my.sharepoint.com") {
        // `personal`, the user, `Documents`, then the path.
        let at_start = parts.first()? == "personal" && parts.get(2)?.eq_ignore_ascii_case("Documents");
        (parts.get(3..).filter(|_| at_start)?, false)
    } else {
        return None;
    };
    (!inside.is_empty()).then(|| (inside.to_vec(), personal))
}

/// Looks for a path in each OneDrive folder of `cloud`, and gives the file as the disk spells it. A personal
/// address is looked for in `OneDrive-Personal` first, another in the other folders first.
fn find(cloud: &Path, inside: &[String], personal: bool) -> Option<PathBuf> {
    let folders = fs::read_dir(cloud).ok()?.filter_map(Result::ok);
    let mut drives: Vec<String> = folders
        .filter_map(|folder| folder.file_name().into_string().ok())
        .filter(|name| name.starts_with("OneDrive"))
        .collect();
    drives.sort_by_key(|name| ((name == "OneDrive-Personal") != personal, name.clone()));

    drives.iter().find_map(|drive| {
        let mut file = cloud.join(drive);
        file.extend(inside);
        // The disk's own spelling of the path: an address may write an accent or a capital another way than the
        // disk does, and the shelf tells two rows apart by their paths, letter for letter. Nothing for a file that
        // is not there.
        fs::canonicalize(file).ok()
    })
}

/// The file's name in a web address, for a line to show: its last part, decoded when it can be.
fn name_in(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or(address);
    let last = path.trim_end_matches('/').rsplit('/').next().unwrap_or(path);
    decode(last).unwrap_or_else(|| last.to_owned())
}

/// Reads the escapes of a web address: `%20` is a space, `%C3%A9` is é. `None` when what comes out is not text.
fn decode(part: &str) -> Option<String> {
    let bytes = part.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        // Two hex digits after a `%` are one byte. A `%` with anything else after it is itself.
        let escaped = (bytes[at] == b'%').then(|| part.get(at + 1..at + 3)).flatten();
        match escaped.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// What macOS says about the app in front. Each call is sent by its name, with `msg_send!`: no library describes
/// these few to Rust here, and none is needed.
#[cfg(target_os = "macos")]
mod mac {
    use std::ptr::{self, NonNull};

    use block2::RcBlock;
    use objc2::{
        class, msg_send,
        rc::{Retained, autoreleasepool},
        runtime::AnyObject,
    };
    use objc2_foundation::NSString;

    /// The system's own name for the app in front, such as `com.microsoft.Word`.
    pub fn front_id() -> Option<String> {
        // Objects from macOS made in here are released when the pool ends.
        autoreleasepool(|_| {
            // Safe: three plain questions that take nothing. Each may answer with nothing, which `Option` holds.
            let id: Option<Retained<NSString>> = unsafe {
                let workspace: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
                let app: Option<Retained<AnyObject>> = msg_send![&*workspace?, frontmostApplication];
                msg_send![&*app?, bundleIdentifier]
            };
            Some(id?.to_string())
        })
    }

    /// The news macOS sends when an app comes to the front, by its name.
    const NEWS: &str = "NSWorkspaceDidActivateApplicationNotification";

    /// Sends that news as macOS would, to whoever listens in Shelf.
    #[cfg(feature = "dev-control")]
    pub fn news() {
        // Safe: the system's own way to send a piece of news by its name, about nothing in particular.
        unsafe {
            let workspace: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
            let center: Option<Retained<AnyObject>> =
                workspace.and_then(|workspace| msg_send![&*workspace, notificationCenter]);
            if let Some(center) = center {
                let _: () = msg_send![
                    &*center,
                    postNotificationName: &*NSString::from_str(NEWS),
                    object: ptr::null::<AnyObject>(),
                ];
            }
        }
    }

    /// Has `heard` called each time an app comes to the front.
    pub fn watch(heard: impl Fn() + 'static) {
        let news = NSString::from_str(NEWS);
        let heard = RcBlock::new(move |_news: NonNull<AnyObject>| heard());
        // Safe: the system's own way to listen for a piece of news with a block, which it copies and keeps. With no
        // queue named, the block runs on the thread the news comes on: the main thread.
        unsafe {
            let workspace: Option<Retained<AnyObject>> = msg_send![class!(NSWorkspace), sharedWorkspace];
            let Some(workspace) = workspace else {
                return;
            };
            let center: Option<Retained<AnyObject>> = msg_send![&*workspace, notificationCenter];
            let Some(center) = center else {
                return;
            };
            let listening: Option<Retained<AnyObject>> = msg_send![
                &*center,
                addObserverForName: &*news,
                object: ptr::null::<AnyObject>(),
                queue: ptr::null::<AnyObject>(),
                usingBlock: &*heard,
            ];
            // Shelf listens until it quits: what would stop the listening is never used, and never let go.
            std::mem::forget(listening);
        }
    }
}

/// For the test aid: what stands in for the app in front, for its answer and for the OneDrive folders, so that a
/// script can try the whole click on scratch folders. A test build never asks a real app.
#[cfg(feature = "dev-control")]
pub mod stand_in {
    use std::{path::PathBuf, sync::Mutex, time::Duration};

    use super::{App, LIMIT};

    struct StandIn {
        front: Option<App>,
        script: Option<String>,
        limit: Duration,
        cloud: PathBuf,
    }

    static NOW: Mutex<StandIn> = Mutex::new(StandIn {
        front: None,
        script: None,
        limit: LIMIT,
        cloud: PathBuf::new(),
    });

    pub fn front() -> Option<App> {
        NOW.lock().unwrap().front
    }

    /// The app Shelf takes to be in front. With `None`, it looks at the real one again.
    pub fn set_front(app: Option<App>) {
        NOW.lock().unwrap().front = app;
    }

    /// The script that stands in for the question, and how long it may take. Until one is given: no answer.
    pub fn script() -> (String, Duration) {
        let now = NOW.lock().unwrap();
        (
            now.script.clone().unwrap_or_else(|| "return \"\"".to_owned()),
            now.limit,
        )
    }

    /// What the app "answers", written as `office-answer` takes it:
    ///
    /// - `a|b|c`: three open files, each a path, a web address or a name alone.
    /// - `!denied`: the person said no to macOS's question.
    /// - `!hung`: the app does not answer. The time limit is one second then.
    pub fn set_answer(answer: &str) {
        let mut now = NOW.lock().unwrap();
        now.limit = LIMIT;
        now.script = Some(match answer {
            "!denied" => {
                "error \"Not authorized to send Apple events to Microsoft PowerPoint.\" number -1743".to_owned()
            }
            "!hung" => {
                now.limit = Duration::from_secs(1);
                "delay 20".to_owned()
            }
            // AppleScript writes a text between quotes, with `\` before a quote or a `\` in it.
            files => {
                let text = files.replace('\\', "\\\\").replace('"', "\\\"").replace('|', "\\n");
                format!("return \"{text}\"")
            }
        });
    }

    /// The folder that stands in for `~/Library/CloudStorage`. Until one is given, no OneDrive file is found: a
    /// test build never looks in the real one.
    pub fn cloud() -> PathBuf {
        NOW.lock().unwrap().cloud.clone()
    }

    pub fn set_cloud(folder: PathBuf) {
        NOW.lock().unwrap().cloud = folder;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// A scratch folder that stands in for `~/Library/CloudStorage`, with a school OneDrive and a personal one.
    /// The names have spaces and accents, as real ones do.
    fn cloud(scratch: &Scratch) -> PathBuf {
        let cloud = scratch.dir().join("CloudStorage");
        for (folder, file) in [
            (
                "OneDrive-Collège du Nord/Physique 203/Labo 4",
                "Mouvement cinématique.pptx",
            ),
            ("OneDrive-Personal/Été 2026", "Budget d'été.xlsx"),
            // Not OneDrive: never looked in.
            ("Dropbox/Été 2026", "Autre.xlsx"),
        ] {
            fs::create_dir_all(cloud.join(folder)).unwrap();
            fs::write(cloud.join(folder).join(file), "x").unwrap();
        }
        // As the disk spells it: the scratch folder is reached through a link on macOS.
        fs::canonicalize(cloud).unwrap()
    }

    #[test]
    fn a_school_address_becomes_the_path_in_the_school_one_drive() {
        let scratch = Scratch::new("office-school");
        let cloud = cloud(&scratch);
        let address = "https://collegedunord-my.sharepoint.com/personal/sam_roy_collegedunord_ca/Documents/\
                       Physique%20203/Labo%204/Mouvement%20cin%C3%A9matique.pptx";
        let file = cloud.join("OneDrive-Collège du Nord/Physique 203/Labo 4/Mouvement cinématique.pptx");
        assert_eq!(place(address, &cloud), Place::Found(file));
    }

    #[test]
    fn a_personal_address_becomes_the_path_in_the_personal_one_drive() {
        let scratch = Scratch::new("office-personal");
        let cloud = cloud(&scratch);
        let file = cloud.join("OneDrive-Personal/Été 2026/Budget d'été.xlsx");
        // The accents escaped, and written as they are.
        let escaped = "https://d.docs.live.net/0123456789abcdef/%C3%89t%C3%A9%202026/Budget%20d'%C3%A9t%C3%A9.xlsx";
        let plain = "https://d.docs.live.net/0123456789abcdef/Été 2026/Budget d'été.xlsx";
        assert_eq!(place(escaped, &cloud), Place::Found(file.clone()));
        assert_eq!(place(plain, &cloud), Place::Found(file.clone()));
        // An accent written as a letter and a mark, and another capital: the same file, spelled as the disk has
        // it, so that it is not on the shelf twice.
        let other = "https://d.docs.live.net/0123456789abcdef/E%CC%81te%CC%81%202026/budget%20d'e%CC%81te%CC%81.xlsx";
        assert_eq!(place(other, &cloud), Place::Found(file));
    }

    #[test]
    fn a_file_that_is_not_there_is_refused_with_its_name() {
        let scratch = Scratch::new("office-missing");
        let cloud = cloud(&scratch);
        let missing = |name: &str| Place::Missing(name.to_owned());

        // Not on this Mac.
        let gone = "https://d.docs.live.net/0123456789abcdef/%C3%89t%C3%A9%202026/Pas%20ici.xlsx";
        assert_eq!(place(gone, &cloud), missing("Pas ici.xlsx"));
        // In a cloud folder that is not OneDrive.
        let other = "https://d.docs.live.net/0123456789abcdef/%C3%89t%C3%A9%202026/Autre.xlsx";
        assert_eq!(place(other, &cloud), missing("Autre.xlsx"));
        // Another kind of address, and one that tries to leave the OneDrive folder.
        assert_eq!(
            place("https://example.com/files/Notes.docx", &cloud),
            missing("Notes.docx")
        );
        let out = "https://d.docs.live.net/0123456789abcdef/../Dropbox/%C3%89t%C3%A9%202026/Autre.xlsx";
        assert_eq!(place(out, &cloud), missing("Autre.xlsx"));
        // A path whose file is gone.
        let path = scratch.dir().join("Gone.pptx");
        assert_eq!(place(path.to_str().unwrap(), &cloud), missing("Gone.pptx"));
    }

    #[test]
    fn a_path_passes_as_it_is_and_a_file_never_saved_has_no_place() {
        let scratch = Scratch::new("office-path");
        let file = scratch.file("Exposé oral.pptx", "x");
        assert_eq!(place(file.to_str().unwrap(), scratch.dir()), Place::Found(file));
        assert_eq!(place("Presentation1", scratch.dir()), Place::Unsaved);
    }

    // The two below run `osascript` on a script that asks no app, so macOS has no question to ask.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_that_does_not_answer_in_time_is_given_up_on() {
        let start = Instant::now();
        assert_eq!(run("delay 20", Duration::from_millis(300)), Err(Refused::Slow));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_no_from_macos_is_told_apart_from_another_failure() {
        let no = "error \"Not authorized to send Apple events to Microsoft Word.\" number -1743";
        assert_eq!(run(no, LIMIT), Err(Refused::NoPermission));
        assert_eq!(run("error \"Something else\" number -50", LIMIT), Err(Refused::Failed));
        assert_eq!(run("return \"a\" & linefeed & \"b\"", LIMIT).as_deref(), Ok("a\nb\n"));
    }
}
