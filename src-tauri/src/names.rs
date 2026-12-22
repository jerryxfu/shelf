//! How a file or a folder is called in a line for the person.

use std::path::Path;

/// The end of a path: the file's or the folder's own name. The whole path would not fit in a line.
pub fn own_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}
