//! Watches the watched folder, and says when something in it changed.
//!
//! The system's own watcher does the waiting (FSEvents on macOS, ReadDirectoryChangesW on Windows, through the
//! `notify` library): while nothing changes, nothing here runs. Plain Rust: what to do about a change is handed in.
//!
//! A change says only "look again". What the folder holds is read by `waiting.rs`, as before.

use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::waiting;

/// A burst of changes ends once nothing has changed for this long.
const QUIET: Duration = Duration::from_millis(300);
/// And never lasts longer than this: a long copy still shows while it goes on.
const LONGEST: Duration = Duration::from_secs(2);

/// A folder being watched. Dropping it ends the watch.
pub struct Watch {
    folder: PathBuf,
    /// The system's watcher. When it is dropped it lets go of its end of the channel, and the thread that listens
    /// at the other end stops.
    _watcher: RecommendedWatcher,
}

impl Watch {
    /// Starts watching `folder` itself, not the folders inside it. `changed` is called once per burst of changes,
    /// on a thread of its own. An error when the folder is not there, or cannot be watched.
    pub fn start(folder: &Path, changed: impl Fn() + Send + 'static) -> notify::Result<Self> {
        // A channel is a queue between two threads: the watcher puts each change in, the thread below takes it out.
        let (send, receive) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(send)?;
        watcher.watch(folder, RecursiveMode::NonRecursive)?;
        thread::spawn(move || bursts(&receive, QUIET, LONGEST, changed));
        Ok(Self {
            folder: folder.to_path_buf(),
            _watcher: watcher,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

/// Calls `changed` once per burst of changes that count, until the watcher is gone.
///
/// A download, an unzip or a copy of several files is many changes in a row. The burst starts at the first one
/// that counts. It ends once none has come for `quiet`, and `longest` after its start at the latest.
fn bursts(changes: &Receiver<notify::Result<Event>>, quiet: Duration, longest: Duration, changed: impl Fn()) {
    // `recv` sleeps until a change comes. It gives an error when the watcher was dropped.
    while let Ok(change) = changes.recv() {
        if !counts(&change) {
            continue;
        }
        let first = Instant::now();
        let mut last = first;
        loop {
            let end = (last + quiet).min(first + longest);
            let wait = end.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                break;
            }
            match changes.recv_timeout(wait) {
                Ok(change) if counts(&change) => last = Instant::now(),
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        changed();
    }
}

/// Whether a change is worth a look: it is about a file the list could show. A download in progress is written to
/// all the time, and Finder keeps its own hidden file in every folder: those are passed over.
fn counts(change: &notify::Result<Event>) -> bool {
    match change {
        // The watcher lost track of something: look.
        Err(_) => true,
        Ok(event) if event.need_rescan() => true,
        // A file that was only opened or read.
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => false,
        Ok(event) => event.paths.iter().any(|path| {
            let name = path.file_name().and_then(|name| name.to_str());
            name.is_some_and(waiting::is_a_finished_file)
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc::Sender};

    use notify::event::{CreateKind, DataChange, ModifyKind};

    use super::*;
    use crate::scratch::Scratch;

    fn change(kind: EventKind, name: &str) -> notify::Result<Event> {
        Ok(Event::new(kind).add_path(Path::new("/downloads").join(name)))
    }

    fn written(name: &str) -> notify::Result<Event> {
        change(EventKind::Modify(ModifyKind::Data(DataChange::Content)), name)
    }

    /// How many times `changed` was called within `wait`.
    fn calls(called: &Receiver<()>, wait: Duration) -> usize {
        thread::sleep(wait);
        called.try_iter().count()
    }

    #[test]
    fn a_burst_of_changes_is_one_update_and_a_download_in_progress_is_none() {
        let (send, receive): (Sender<notify::Result<Event>>, _) = mpsc::channel();
        let (call, called) = mpsc::channel();
        let quiet = Duration::from_millis(60);
        thread::spawn(move || {
            bursts(&receive, quiet, Duration::from_secs(5), move || {
                let _ = call.send(());
            });
        });

        // A browser writes to its unfinished file, and Finder to its own.
        for _ in 0..5 {
            send.send(written("lecture.pdf.crdownload")).unwrap();
            send.send(written(".DS_Store")).unwrap();
        }
        assert_eq!(calls(&called, quiet * 4), 0);

        // The download ends, and three more files are copied in, while another download goes on.
        send.send(change(EventKind::Create(CreateKind::File), "lecture.pdf"))
            .unwrap();
        for name in ["a.pdf", "b.pdf", "c.pdf"] {
            send.send(change(EventKind::Create(CreateKind::File), name)).unwrap();
            send.send(written(name)).unwrap();
            send.send(written("other.zip.part")).unwrap();
        }
        assert_eq!(calls(&called, quiet * 4), 1);

        // A later change is a burst of its own.
        send.send(written("a.pdf")).unwrap();
        assert_eq!(calls(&called, quiet * 4), 1);
    }

    #[test]
    fn a_change_that_never_stops_still_gives_an_update() {
        let (send, receive) = mpsc::channel();
        let (call, called) = mpsc::channel();
        thread::spawn(move || {
            bursts(
                &receive,
                Duration::from_millis(200),
                Duration::from_millis(100),
                move || {
                    let _ = call.send(());
                },
            );
        });

        // A long copy: a change every 20 ms, for longer than the longest burst.
        for _ in 0..10 {
            send.send(written("film.mkv")).unwrap();
            thread::sleep(Duration::from_millis(20));
        }

        assert!(called.try_iter().count() >= 1);
    }

    /// The real thing, on a real folder: slow next to the others, and the one that says the system's watcher is
    /// wired up.
    #[test]
    fn a_file_that_arrives_in_the_folder_is_noticed_and_an_unfinished_one_is_not() {
        let scratch = Scratch::new("sift-watch");
        let (call, called) = mpsc::channel();
        let watch = Watch::start(scratch.dir(), move || {
            let _ = call.send(());
        })
        .unwrap();
        assert_eq!(watch.folder(), scratch.dir());
        // The system may still tell of the folder being made, a moment ago.
        thread::sleep(Duration::from_millis(700));
        let _ = called.try_iter().count();

        scratch.file("lecture.pdf.crdownload", "half of it");
        assert!(called.recv_timeout(Duration::from_millis(1200)).is_err());

        fs::rename(
            scratch.dir().join("lecture.pdf.crdownload"),
            scratch.dir().join("lecture.pdf"),
        )
        .unwrap();
        assert!(called.recv_timeout(Duration::from_secs(10)).is_ok());

        // A folder that is not there cannot be watched.
        assert!(Watch::start(&scratch.dir().join("nowhere"), || {}).is_err());
    }
}
