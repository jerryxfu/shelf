//! A file's picture, as Finder shows it: the first page of a PDF, the picture itself for an image, and for the rest
//! the icon of the file's kind.
//!
//! macOS makes it (Quick Look, the part of the system behind Finder's previews), in a process of its own. The
//! picture comes back as PNG, ready for the page to show.
//!
//! The same part of the system gives a file's first page as a plain picture, large enough to read. Sift reads the
//! text in it (`sift/inside.rs`) for the kinds of file it cannot read in any other way.
//!
//! On Windows there is no picture yet: the page draws a plain icon. Windows has one call for this too
//! (`IShellItemImageFactory`), to write once Shelf has run there.

use std::path::Path;

#[cfg(target_os = "macos")]
pub use platform::{Picture, first_page};

/// The picture of the file at `path`, as PNG, in a square of `points` by `points`. `scale` is how many pixels the
/// screen has per point: 2 on a Retina screen.
///
/// `None` when there is no picture: this is not macOS, or the system took too long. A file that is gone still gets
/// the icon of its kind, which macOS reads from the end of its name.
pub fn png(path: &Path, points: f64, scale: f64) -> Option<Vec<u8>> {
    platform::png(path, points, scale)
}

/// The side of a file's picture in a row of the panel, in points: on a card in Sift, and on the shelf.
const ROW: f64 = 34.0;

/// The picture for a row of the panel. `scale` is what the page says of its screen.
pub fn in_row(path: &Path, scale: f64) -> Option<Vec<u8>> {
    // Between a plain screen and the sharpest ones. Anything else is not a screen.
    let scale = if scale.is_finite() { scale.clamp(1.0, 3.0) } else { 2.0 };
    png(path, ROW, scale)
}

// The calls into macOS are marked `unsafe`: Rust cannot check what a function written in another language does with
// what it is given. Each one here is used as Apple documents it.
#[cfg(target_os = "macos")]
mod platform {
    use std::{path::Path, sync::mpsc, time::Duration};

    pub use objc2_quick_look_thumbnailing::QLThumbnailRepresentation as Picture;

    use block2::RcBlock;
    use objc2::{AnyThread, rc::autoreleasepool, runtime::AnyObject};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_core_foundation::CGSize;
    use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
    use objc2_quick_look_thumbnailing::{
        QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes as Kinds, QLThumbnailGenerator,
    };

    /// How long to wait for the system. A picture takes about 10 ms. A file kept in the cloud and not downloaded
    /// can take much longer, and the row should not wait for it.
    const WAIT: Duration = Duration::from_secs(3);

    pub fn png(path: &Path, points: f64, scale: f64) -> Option<Vec<u8>> {
        // As Finder draws it: a page with its shadow, a photo with round corners, in a square of its own. The best
        // there is: a real preview where the system can make one, the kind's icon otherwise.
        picture(path, points, scale, Kinds::All, true, WAIT, encode)
    }

    /// The first page of the file at `path` as a plain picture, `side` pixels on its longer side, handed to `read`.
    /// Gives what `read` gives. `None` when the system can draw no page for this kind of file, or when the two
    /// together take longer than `wait`.
    pub fn first_page<T: Send + 'static>(
        path: &Path,
        side: f64,
        wait: Duration,
        read: impl Fn(&Picture) -> Option<T> + 'static,
    ) -> Option<T> {
        // A real page only: the icon of the file's kind has nothing to read.
        picture(path, side, 1.0, Kinds::Thumbnail, false, wait, read)
    }

    /// Asks Quick Look for a picture of the file, and gives what `then` makes of it.
    fn picture<T: Send + 'static>(
        path: &Path,
        points: f64,
        scale: f64,
        kinds: Kinds,
        as_in_finder: bool,
        wait: Duration,
        then: impl Fn(&Picture) -> Option<T> + 'static,
    ) -> Option<T> {
        // The system answers later, on a thread of its own. A channel carries the answer back to this one.
        let (answer, answered) = mpsc::channel();

        // Objects from macOS made in here are released when the pool ends.
        autoreleasepool(|_| {
            let url = NSURL::from_file_path(path)?;
            // Safe: the request is made the way Apple documents, with a size and a scale that are plain numbers.
            let request = unsafe {
                QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                    QLThumbnailGenerationRequest::alloc(),
                    &url,
                    CGSize::new(points, points),
                    scale,
                    kinds,
                )
            };
            // Safe: a plain setter.
            unsafe { request.setIconMode(as_in_finder) };

            // What macOS calls when the picture is ready, or when there is none.
            let ready = RcBlock::new(move |picture: *mut Picture, _error: *mut NSError| {
                // Safe: the pointer is null or a picture that lives until this call returns, and it is not kept.
                let made = unsafe { picture.as_ref() }.and_then(&then);
                // Nobody listens any more when the wait was too long. That is fine.
                let _ = answer.send(made);
            });
            // Safe: the request and the block both live until the call returns, and macOS keeps its own copy of
            // the block for later.
            unsafe {
                QLThumbnailGenerator::sharedGenerator()
                    .generateBestRepresentationForRequest_completionHandler(&request, &ready);
            }
            Some(())
        })?;

        answered.recv_timeout(wait).ok().flatten()
    }

    /// A picture from Quick Look as the bytes of a PNG file.
    fn encode(picture: &Picture) -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            // Safe: a plain getter.
            let image = unsafe { picture.CGImage() };
            let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
            // Safe: PNG takes no properties, so the dictionary is empty.
            let png = unsafe {
                bitmap.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &NSDictionary::<NSString, AnyObject>::new(),
                )
            }?;
            Some(png.to_vec())
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use std::path::Path;

    pub fn png(_path: &Path, _points: f64, _scale: f64) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// The first bytes of every PNG file.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

    #[test]
    fn a_file_has_a_picture() {
        let scratch = Scratch::new("preview");
        let notes = scratch.file("notes.txt", "A made-up handout.\n");

        let picture = png(&notes, 28.0, 2.0).expect("macOS gave no picture");

        assert!(picture.starts_with(PNG));
    }
}
