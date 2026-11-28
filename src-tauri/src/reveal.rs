//! Shows a file in the system's file manager, selected in its folder: Finder on macOS, Explorer on Windows.
//!
//! No library is needed: each system has a command for it.

use std::{fs, io, path::Path, process::Command};

/// Opens the folder `path` is in, with `path` selected. It waits for the system's command to return, which is quick,
/// but call it away from the main thread all the same.
pub fn show(path: &Path) -> io::Result<()> {
    // Asked first, to give a clear error. What the commands answer for a missing file differs per system.
    fs::symlink_metadata(path)?;
    // Explorer answers "failed" even when it worked, so what the command answers is not looked at.
    command(path)?.status()?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn command(path: &Path) -> io::Result<Command> {
    let mut command = Command::new("open");
    command.arg("-R").arg(path);
    Ok(command)
}

// Written from the documentation: it compiles for Windows, but it has never run there.
#[cfg(target_os = "windows")]
fn command(path: &Path) -> io::Result<Command> {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("explorer");
    // Explorer reads its arguments its own way: `/select,` then the path in quotes. `raw_arg` hands that over as it
    // is, where `arg` would add quotes of its own around the whole of it.
    command.raw_arg(format!("/select,\"{}\"", path.display()));
    Ok(command)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn command(_path: &Path) -> io::Result<Command> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}
