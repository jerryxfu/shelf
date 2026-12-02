//! What is written inside a file, read by macOS itself: `clues.rs` asks, and decides which way suits which file.
//!
//! Three ways, and no library of Shelf's own for any of them:
//!
//! - `pdf`: the text of a PDF's pages, with PDFKit, the part of the system behind Preview.
//! - `words`: the text of a Word file and its like, with the reader TextEdit uses.
//! - `seen`: the text macOS recognises in a picture of the file's first page. Quick Look draws that picture, as it
//!   does for Finder, so this works for every kind of file Finder can preview: a scanned PDF, a screenshot, slides, a
//!   spreadsheet. It is the slowest of the three, and the one that needs no code for each kind.
//!
//! On Windows nothing is read yet, and each of the three gives nothing. Windows has no call for the text of a PDF.

use std::path::Path;

/// The text of the first pages of the PDF at `path`, until it has `letters` letters. `None` when it cannot be read.
/// A scan has pages and no text: it gives an empty text.
pub fn pdf(path: &Path, letters: usize) -> Option<String> {
    platform::pdf(path, letters)
}

/// The text of the Word file at `path`: `.docx`, `.doc`, `.rtf` or `.odt`. `None` when it cannot be read.
pub fn words(path: &Path) -> Option<String> {
    platform::words(path)
}

/// The text macOS recognises in a picture of the first page of the file at `path`, line by line. `None` when the
/// system can draw no page for it, or sees no text in it.
///
/// It takes a few tenths of a second. The very first time after Shelf was built or updated it takes much longer,
/// about 25 seconds on the Mac this was written on: the system gets its reader ready, once.
pub fn seen(path: &Path) -> Option<String> {
    platform::seen(path)
}

// The calls into macOS are marked `unsafe`: Rust cannot check what a function written in another language does with
// what it is given. Each one here is used as Apple documents it.
//
// PDFKit and Vision, the part of the system that recognises text, have no library here that describes them to Rust,
// and none is needed for so few calls: each is sent by its name, with `msg_send!`, to a class found by its name.
#[cfg(target_os = "macos")]
mod platform {
    use std::{path::Path, time::Duration};

    use objc2::{
        AnyThread, msg_send,
        rc::{Allocated, Retained, autoreleasepool},
        runtime::{AnyClass, AnyObject},
    };
    use objc2_app_kit::NSAttributedStringDocumentFormats;
    use objc2_foundation::{NSArray, NSAttributedString, NSDictionary, NSError, NSString, NSURL};

    use crate::preview::{self, Picture};

    /// How many pages of a PDF are read at most.
    const PAGES: usize = 5;
    /// The longer side of the picture of a first page, in pixels. Small print is read without a slip at this size,
    /// and with one now and then at half of it.
    const SIDE: f64 = 2048.0;
    /// How long the picture and its reading may take. Long enough for the very first reading.
    const WAIT: Duration = Duration::from_secs(60);

    // These two lines only say that Shelf uses these parts of the system, so that their classes can be found.
    #[link(name = "PDFKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "Vision", kind = "framework")]
    unsafe extern "C" {}

    pub fn pdf(path: &Path, letters: usize) -> Option<String> {
        // Objects from macOS made in here are released when the pool ends.
        autoreleasepool(|_| {
            let url = NSURL::from_file_path(path)?;
            let class = AnyClass::get(c"PDFDocument")?;
            // Safe: `alloc` then `initWithURL:` is how a PDFDocument is made, and it gives nothing for a file that
            // is not a PDF.
            let document: Retained<AnyObject> = unsafe {
                let place: Allocated<AnyObject> = msg_send![class, alloc];
                let document: Option<Retained<AnyObject>> = msg_send![place, initWithURL: &*url];
                document
            }?;
            // Safe: a plain getter that gives a number.
            let pages: usize = unsafe { msg_send![&*document, pageCount] };
            let mut text = String::new();
            for page in 0..pages.min(PAGES) {
                // Safe: the page's number is below the count, and both calls give an object or nothing.
                let on_page: Option<Retained<NSString>> = unsafe {
                    let page: Option<Retained<AnyObject>> = msg_send![&*document, pageAtIndex: page];
                    page.and_then(|page| msg_send![&*page, string])
                };
                if let Some(on_page) = on_page {
                    text.push_str(&on_page.to_string());
                    text.push('\n');
                }
                if text.chars().count() >= letters {
                    break;
                }
            }
            Some(text)
        })
    }

    pub fn words(path: &Path) -> Option<String> {
        autoreleasepool(|_| {
            let url = NSURL::from_file_path(path)?;
            // Safe: with no options the system tells the kind of file by itself, and what it would say about the
            // document is not asked for.
            let read = unsafe {
                NSAttributedString::initWithURL_options_documentAttributes_error(
                    NSAttributedString::alloc(),
                    &url,
                    &NSDictionary::new(),
                    None,
                )
            };
            Some(read.ok()?.string().to_string())
        })
    }

    pub fn seen(path: &Path) -> Option<String> {
        preview::first_page(path, SIDE, WAIT, recognised)
    }

    /// The text macOS recognises in a picture, line by line, from the top. As it comes, it reads French and
    /// English, accents included, so no language is named here.
    fn recognised(picture: &Picture) -> Option<String> {
        autoreleasepool(|_| {
            let (asks, reads) = (
                AnyClass::get(c"VNRecognizeTextRequest")?,
                AnyClass::get(c"VNImageRequestHandler")?,
            );
            // Safe: a plain getter.
            let image = unsafe { picture.CGImage() };
            // Safe: `new` makes the request as it comes: the careful reading, not the fast one.
            let request: Retained<AnyObject> = unsafe { msg_send![asks, new] };
            // Safe: the reader is made from a picture that lives until the end of this function, with no options.
            let reader: Retained<AnyObject> = unsafe {
                let place: Allocated<AnyObject> = msg_send![reads, alloc];
                msg_send![place, initWithCGImage: &*image, options: &*NSDictionary::<NSString, AnyObject>::new()]
            };
            // Safe: the call takes a list of requests and returns when they are done. `error: _` turns what it says
            // went wrong into a `Result`.
            let done: Result<(), Retained<NSError>> =
                unsafe { msg_send![&*reader, performRequests: &*NSArray::from_slice(&[&*request]), error: _] };
            done.ok()?;
            // Safe: once done, the request holds a list of the lines it found, or nothing.
            let found: Option<Retained<NSArray<AnyObject>>> = unsafe { msg_send![&*request, results] };
            let mut text = String::new();
            for line in found?.iter() {
                // Safe: each line found gives a list of what it may say, best first, and each of those its text.
                let best: Option<Retained<NSString>> = unsafe {
                    let readings: Retained<NSArray<AnyObject>> = msg_send![&*line, topCandidates: 1_usize];
                    readings.firstObject().map(|reading| msg_send![&*reading, string])
                };
                if let Some(best) = best {
                    text.push_str(&best.to_string());
                    text.push('\n');
                }
            }
            Some(text)
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use std::path::Path;

    pub fn pdf(_path: &Path, _letters: usize) -> Option<String> {
        None
    }

    pub fn words(_path: &Path) -> Option<String> {
        None
    }

    pub fn seen(_path: &Path) -> Option<String> {
        None
    }
}
