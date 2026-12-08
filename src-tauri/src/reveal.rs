//! Shows a file in the system's file manager, selected in its folder: Finder on macOS, Explorer on Windows. And
//! opens a file in its default app, as a double click there does.
//!
//! No library is needed: each system has a command for both.

use std::{fs, io, path::Path, process::Command};

/// Opens the folder `path` is in, with `path` selected. It waits for the system's command to return, which is quick,
/// but call it away from the main thread all the same.
pub fn show(path: &Path) -> io::Result<()> {
    // Asked first, to give a clear error. What the commands answer for a missing file differs per system.
    fs::symlink_metadata(path)?;
    // Explorer answers "failed" even when it worked, so what the command answers is not looked at.
    command(path, true)?.status()?;
    Ok(())
}

/// Opens `path` in its default app. A folder opens in the file manager. As for [`show`], call it away from the main
/// thread.
pub fn open(path: &Path) -> io::Result<()> {
    // Asked first, for the same clear error. `metadata` follows a link: one that leads nowhere has nothing to open.
    fs::metadata(path)?;
    let answer = command(path, false)?.status()?;
    // Explorer's answer says nothing, as above. On macOS it is "failed" when no app opens this kind of file.
    if cfg!(target_os = "macos") && !answer.success() {
        return Err(io::Error::other("no app opens this kind of file"));
    }
    Ok(())
}

/// The system's command for `path`: to show it selected in its folder (`select`), or to open it.
#[cfg(target_os = "macos")]
fn command(path: &Path, select: bool) -> io::Result<Command> {
    let mut command = Command::new("open");
    if select {
        command.arg("-R");
    }
    command.arg(path);
    Ok(command)
}

// Written from the documentation: it compiles for Windows, but it has never run there.
#[cfg(target_os = "windows")]
fn command(path: &Path, select: bool) -> io::Result<Command> {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("explorer");
    // Explorer reads its arguments its own way: `/select,` then the path in quotes. `raw_arg` hands that over as it
    // is, where `arg` would add quotes of its own around the whole of it. Given a file's path alone, Explorer opens
    // the file in its default app.
    let select = if select { "/select," } else { "" };
    command.raw_arg(format!("{select}\"{}\"", path.display()));
    Ok(command)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn command(_path: &Path, _select: bool) -> io::Result<Command> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}
