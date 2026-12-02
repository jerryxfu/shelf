//! What Sift knows about a file before it asks a model where it goes: its name, its size, where it was downloaded
//! from, and the text it starts with.
//!
//! Nothing here asks anything: `guess.rs` writes the question. Only the start of a file is ever read. How it is read
//! goes by the end of the file's name (`reader_for`): a text file as it is, a PDF and a Word file by the system's own
//! readers, and any other file by the text the system recognises in a picture of its first page. Those three are in
//! `inside.rs`, and are macOS only for now.

use std::{fs::File, io::Read, path::Path};

use super::inside;

/// How much of a file's text the model gets, in letters: about the first page. An answer takes as long with 6,000
/// letters as with none, so this is not about time: past the first page a text says little more about its subject.
const TEXT: usize = 3000;
/// How much of a text file is read, in bytes: enough for that many letters, whatever the letters.
const START: usize = 4 * TEXT;
/// How many letters and digits a text must have to count as one. A scanned PDF has a page and no text, and a photo
/// may show a word or two: neither is a clue.
const SAYS_SOMETHING: usize = 20;
/// How long an address may be.
const ADDRESS: usize = 200;

/// How the name of a file that is plain text ends.
const TEXT_KINDS: &[&str] = &[
    "txt", "md", "csv", "tsv", "tex", "html", "htm", "json", "xml", "yaml", "yml", "srt", "py", "js", "ts", "java",
    "kt", "go", "rs", "c", "h", "cpp", "sql", "sh",
];

/// How the name of a Word file, or one the system reads in the same way, ends.
const WORD_KINDS: &[&str] = &["docx", "doc", "rtf", "odt"];

/// What is known about a file.
#[derive(Debug, Default, PartialEq)]
pub struct Clues {
    pub name: String,
    /// In bytes.
    pub size: u64,
    /// The addresses it was downloaded from, as the browser wrote them down: the file's own, then the page's. Empty
    /// when the browser wrote none, as in a private window.
    pub from: Vec<String>,
    /// The text it starts with, when it could be read.
    pub text: Option<String>,
}

/// Gathers what is known about the file at `path`.
pub fn gather(path: &Path, name: &str, size: u64) -> Clues {
    Clues {
        name: name.to_owned(),
        size,
        from: downloaded_from(path),
        text: text_of(path, name),
    }
}

/// A way to read the text of a file.
#[derive(Debug, PartialEq)]
enum Reader {
    /// The file is text: its bytes are its letters.
    Plain,
    /// The system's reader for PDFs. A scan has no text, so its first page is read as a picture.
    Pdf,
    /// The system's reader for Word files.
    Words,
    /// The text the system recognises in a picture of the first page: for every other kind of file.
    Picture,
}

/// The way to read a file, by the end of its name.
fn reader_for(name: &str) -> Reader {
    let kind = Path::new(name)
        .extension()
        .map(|kind| kind.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match kind.as_str() {
        kind if TEXT_KINDS.contains(&kind) => Reader::Plain,
        "pdf" => Reader::Pdf,
        kind if WORD_KINDS.contains(&kind) => Reader::Words,
        _ => Reader::Picture,
    }
}

/// The text a file starts with. `None` when it cannot be read, or says nothing.
fn text_of(path: &Path, name: &str) -> Option<String> {
    let seen = || inside::seen(path).filter(|text| says_something(text));
    let text = match reader_for(name) {
        Reader::Plain => plain(path),
        Reader::Pdf => (inside::pdf(path, TEXT).filter(|text| says_something(text))).or_else(seen),
        Reader::Words => inside::words(path).or_else(seen),
        Reader::Picture => seen(),
    };
    start(&text?)
}

/// The start of a text file. `None` when it cannot be read, or is not text after all.
fn plain(path: &Path) -> Option<String> {
    let mut start = Vec::new();
    File::open(path).ok()?.take(START as u64).read_to_end(&mut start).ok()?;
    // A zero byte is the sign of a file that is not text, whatever its name says.
    (!start.contains(&0)).then(|| String::from_utf8_lossy(&start).into_owned())
}

/// Whether a text is long enough to be a clue.
fn says_something(text: &str) -> bool {
    text.chars().filter(|letter| letter.is_alphanumeric()).count() >= SAYS_SOMETHING
}

/// The start of a text as the model gets it: without its empty lines and the space around each line, and cut to a
/// length. `None` when nothing is left.
fn start(text: &str) -> Option<String> {
    let lines: Vec<&str> = (text.lines().map(str::trim)).filter(|line| !line.is_empty()).collect();
    let text: String = lines.join("\n").chars().take(TEXT).collect();
    (!text.is_empty()).then_some(text)
}

/// An address without what follows its `?`, which is often a key and never a clue, and cut to a length.
fn tidy(address: &str) -> String {
    let address = address.split('?').next().unwrap_or(address);
    address.chars().take(ADDRESS).collect()
}

/// Where the file was downloaded from. Browsers write it next to the file, in a note the system keeps for it.
#[cfg(target_os = "macos")]
fn downloaded_from(path: &Path) -> Vec<String> {
    let Some(note) = where_from::note(path) else {
        return Vec::new();
    };
    let addresses = where_from::texts(&note).into_iter();
    addresses
        .filter(|text| text.starts_with("http"))
        .map(|address| tidy(&address))
        .collect()
}

/// On Windows the note is a small text file behind the file's own name: `lab.pdf:Zone.Identifier`.
#[cfg(target_os = "windows")]
fn downloaded_from(path: &Path) -> Vec<String> {
    let mut behind = path.as_os_str().to_owned();
    behind.push(":Zone.Identifier");
    std::fs::read_to_string(behind).map_or_else(|_| Vec::new(), |note| zone_addresses(&note))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn downloaded_from(_path: &Path) -> Vec<String> {
    Vec::new()
}

/// The addresses in a Windows zone note: the file's own (`HostUrl`), then the page's (`ReferrerUrl`).
#[cfg(any(target_os = "windows", test))]
fn zone_addresses(note: &str) -> Vec<String> {
    let line = |key: &str| note.lines().find_map(|line| line.trim().strip_prefix(key));
    let addresses = [line("HostUrl="), line("ReferrerUrl=")].into_iter().flatten();
    addresses
        .filter(|address| address.starts_with("http"))
        .map(tidy)
        .collect()
}

/// The note macOS keeps with a downloaded file, called `kMDItemWhereFroms`: a list of addresses, in Apple's binary
/// property list format. Rust's standard library reads neither, so the system is asked directly with `getxattr`,
/// and the few pieces of the format a list of texts uses are read here. No library is needed for that.
#[cfg(any(target_os = "macos", test))]
mod where_from {
    /// Every text in a binary property list, in the order the file has them. Empty when it is not one.
    pub fn texts(list: &[u8]) -> Vec<String> {
        read(list).unwrap_or_default()
    }

    fn read(list: &[u8]) -> Option<Vec<String>> {
        if !list.starts_with(b"bplist00") {
            return None;
        }
        // The last 32 bytes say where the table of the objects' places is, and how it is written.
        let tail = list.get(list.len().checked_sub(32)?..)?;
        let place_size = usize::from(tail[6]);
        let objects = usize::try_from(number(&tail[8..16])?).ok()?;
        let table = usize::try_from(number(&tail[24..32])?).ok()?;

        let mut texts = Vec::new();
        // A note with more than this is not a list of addresses.
        for object in 0..objects.min(64) {
            let entry = table.checked_add(object.checked_mul(place_size)?)?;
            let place = usize::try_from(number(list.get(entry..entry.checked_add(place_size)?)?)?).ok()?;
            if let Some(text) = text_at(list, place) {
                texts.push(text);
            }
        }
        Some(texts)
    }

    /// The text that starts at `place`. `None` when what is there is not a text.
    fn text_at(list: &[u8], place: usize) -> Option<String> {
        let marker = *list.get(place)?;
        // The first half of the byte says what it is: 5 is text in ASCII, 6 is text in UTF-16.
        let kind = marker >> 4;
        if kind != 5 && kind != 6 {
            return None;
        }
        // The second half is its length. 15 means: too long for that, the length follows as a number.
        let (length, start) = match marker & 0x0f {
            0x0f => {
                let size = 1_usize << (*list.get(place + 1)? & 0x0f);
                let length = number(list.get(place + 2..place + 2 + size)?)?;
                (usize::try_from(length).ok()?, place + 2 + size)
            }
            length => (usize::from(length), place + 1),
        };
        if kind == 5 {
            let bytes = list.get(start..start.checked_add(length)?)?;
            return Some(String::from_utf8_lossy(bytes).into_owned());
        }
        let bytes = list.get(start..start.checked_add(length.checked_mul(2)?)?)?;
        let (pairs, _) = bytes.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        Some(String::from_utf16_lossy(&units))
    }

    /// A number written most significant byte first, in 1 to 8 bytes.
    fn number(bytes: &[u8]) -> Option<u64> {
        if bytes.is_empty() || bytes.len() > 8 {
            return None;
        }
        Some(bytes.iter().fold(0, |number, byte| number << 8 | u64::from(*byte)))
    }

    /// The note itself, as the system keeps it. `None` when the file has none.
    #[cfg(target_os = "macos")]
    pub fn note(path: &std::path::Path) -> Option<Vec<u8>> {
        use std::{
            ffi::{CString, c_char, c_int, c_void},
            os::unix::ffi::OsStrExt,
        };

        /// A note larger than this is not a list of addresses.
        const MOST: usize = 64 * 1024;

        // A function of the system, written in C. Rust cannot check how it is used, so every call is `unsafe`.
        unsafe extern "C" {
            fn getxattr(
                path: *const c_char,
                name: *const c_char,
                value: *mut c_void,
                size: usize,
                position: u32,
                options: c_int,
            ) -> isize;
        }

        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let name = c"com.apple.metadata:kMDItemWhereFroms";
        // SAFETY: both texts end with a zero byte and live until the call returns. With no place to write to and
        // a size of 0, the system only says how long the note is.
        let length = unsafe { getxattr(path.as_ptr(), name.as_ptr(), std::ptr::null_mut(), 0, 0, 0) };
        let length = usize::try_from(length)
            .ok()
            .filter(|length| (1..=MOST).contains(length))?;
        let mut note = vec![0_u8; length];
        // SAFETY: as above, and the system writes at most `note.len()` bytes into `note`.
        let read = unsafe { getxattr(path.as_ptr(), name.as_ptr(), note.as_mut_ptr().cast(), note.len(), 0, 0) };
        note.truncate(usize::try_from(read).ok()?);
        Some(note)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// The bytes written as pairs of hexadecimal digits.
    fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn the_addresses_are_read_from_the_note_macos_keeps() {
        // Made by `plutil -convert binary1` from a list of two addresses. The first is 79 letters, the second 49.
        let note = bytes(
            "62706c6973743030a201025f104f68747470733a2f2f6d6f6f646c652e636f6c6c6567652e6578616d706c652f706c7567696e\
             66696c652e7068702f3132332f6c61626f352f7363616e5f303034322e7064663f746f6b656e3d6162635f103168747470733a\
             2f2f6d6f6f646c652e636f6c6c6567652e6578616d706c652f636f757273652f6368696d69652d3230322f080b5d0000000000\
             000101000000000000000300000000000000000000000000000091",
        );
        assert_eq!(
            where_from::texts(&note),
            [
                "https://moodle.college.example/pluginfile.php/123/labo5/scan_0042.pdf?token=abc",
                "https://moodle.college.example/course/chimie-202/"
            ]
        );

        // A short text, and one with an accent, which the format writes two bytes a letter.
        let short = bytes(
            "62706c6973743030a201025d687474703a2f2f612e696f2f78640063006100660\
             0e9080b190000000000000101000000000000000300000000000000000000000000000022",
        );
        assert_eq!(where_from::texts(&short), ["http://a.io/x", "café"]);

        // Anything else gives nothing, and never a crash.
        assert!(where_from::texts(b"not a list").is_empty());
        assert!(where_from::texts(&note[..40]).is_empty());
    }

    #[test]
    fn an_address_loses_what_follows_its_question_mark() {
        assert_eq!(
            tidy("https://moodle.college.example/labo5/scan_0042.pdf?token=abc"),
            "https://moodle.college.example/labo5/scan_0042.pdf"
        );
        assert_eq!(
            zone_addresses(
                "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://a.example/page\r\nHostUrl=https://a.example/f.pdf?k=1\r\n"
            ),
            ["https://a.example/f.pdf", "https://a.example/page"]
        );
    }

    #[test]
    fn only_the_start_of_a_text_file_is_read() {
        let scratch = Scratch::new("sift-clues");
        let notes = scratch.file("notes.TXT", &format!("  La Révolution française{}", "é".repeat(5000)));
        let not_text = scratch.file("odd.txt", "a\0b");

        let clues = gather(&notes, "notes.TXT", 9);
        assert_eq!(clues.name, "notes.TXT");
        let text = clues.text.unwrap();
        assert!(text.starts_with("La Révolution française"));
        assert_eq!(text.chars().count(), TEXT);

        assert_eq!(gather(&not_text, "odd.txt", 3).text, None);
        // No browser wrote where these came from.
        assert!(clues.from.is_empty());
    }

    #[test]
    fn the_way_a_file_is_read_goes_by_the_end_of_its_name() {
        assert_eq!(reader_for("notes.md"), Reader::Plain);
        assert_eq!(reader_for("Lab 5.PDF"), Reader::Pdf);
        for word in ["essay.docx", "old.doc", "letter.rtf", "cours.odt"] {
            assert_eq!(reader_for(word), Reader::Words, "{word}");
        }
        // Every other kind: the system may still draw its first page.
        for other in ["slides.pptx", "IMG_2291.png", "installer.dmg", "no ending"] {
            assert_eq!(reader_for(other), Reader::Picture, "{other}");
        }
    }

    #[test]
    fn a_text_is_given_without_its_empty_lines_and_only_when_it_says_something() {
        assert_eq!(
            start("\n  Laboratoire 5  \r\n\n\n\tTitrage acide-base\n").as_deref(),
            Some("Laboratoire 5\nTitrage acide-base")
        );
        assert_eq!(start(" \n\t\n"), None);

        // A scan's empty page, and the two words on a photo, are no clue.
        assert!(!says_something("\n \n"));
        assert!(!says_something("STOP — 12"));
        assert!(says_something("Devoir 4 : cinématique à deux dimensions"));
    }

    /// A PDF with one page that says "Chimie 202 - Laboratoire 5: titrage acide-base", made by hand: the smallest
    /// file PDFKit reads.
    #[cfg(target_os = "macos")]
    const SMALL_PDF: &str = "%PDF-1.4\n\
        1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
        2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
        3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents 4 0 R\
        /Resources<</Font<</F1 5 0 R>>>>>>endobj\n\
        4 0 obj<</Length 74>>stream\n\
        BT /F1 18 Tf 72 700 Td (Chimie 202 - Laboratoire 5: titrage acide-base) Tj ET\n\
        endstream endobj\n\
        5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj\n\
        trailer<</Root 1 0 R>>\n";

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pdf_and_a_word_file_are_read_by_the_system() {
        let scratch = Scratch::new("sift-clues-inside");
        let handout = scratch.file("scan_0042.pdf", SMALL_PDF);
        let essay = scratch.file(
            "Document1.rtf",
            "{\\rtf1\\ansi Ambition and guilt in Macbeth\\par An essay for English.}",
        );
        let broken = scratch.file("broken.pdf", "%PDF-1.7 and nothing else");

        assert_eq!(
            gather(&handout, "scan_0042.pdf", 9).text.as_deref(),
            Some("Chimie 202 - Laboratoire 5: titrage acide-base")
        );
        assert_eq!(
            gather(&essay, "Document1.rtf", 9).text.as_deref(),
            Some("Ambition and guilt in Macbeth\nAn essay for English.")
        );
        // A file that only looks like a PDF gives no text, and no crash.
        assert_eq!(gather(&broken, "broken.pdf", 9).text, None);
    }
}
