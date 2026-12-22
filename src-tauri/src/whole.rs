//! Writes one of Shelf's own files so that it is always whole, even if Shelf stops halfway through writing.
//!
//! Plain Rust: nothing here knows about Tauri.

use std::{fs, io, path::Path};

use serde::Serialize;

/// Writes `value` to `file` as JSON laid out to be read, in place of what was there. The folder is made if needed.
///
/// It is written under another name first, then renamed, so what was there is only replaced by a complete file.
pub fn write(file: &Path, value: &impl Serialize) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');

    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let unfinished = file.with_added_extension("tmp");
    fs::write(&unfinished, text)?;
    fs::rename(unfinished, file)
}
