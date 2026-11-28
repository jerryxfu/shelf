//! A file's picture, as Finder shows it: the first page of a PDF, the picture itself for an image, and for the rest
//! the icon of the file's kind.
//!
//! macOS makes it (Quick Look, the part of the system behind Finder's previews), in a process of its own. The
//! picture comes back as PNG, ready for the page to show.
//!
//! On Windows there is no picture yet: the page draws a plain icon. Windows has one call for this too
//! (`IShellItemImageFactory`), to write once Shelf has run there.

use std::path::Path;

/// The picture of the file at `path`, as PNG, in a square of `points` by `points`. `scale` is how many pixels the
/// screen has per point: 2 on a Retina screen.
///
/// `None` when there is no picture: this is not macOS, or the system took too long. A file that is gone still gets
/// the icon of its kind, which macOS reads from the end of its name.
pub fn png(path: &Path, points: f64, scale: f64) -> Option<Vec<u8>> {
    platform::png(path, points, scale)
}

// The calls into macOS are marked `unsafe`: Rust cannot check what a function written in another language does with
// what it is given. Each one here is used as Apple documents it.
#[cfg(target_os = "macos")]
mod platform {
    use std::{path::Path, sync::mpsc, time::Duration};

    use block2::RcBlock;
    use objc2::{AnyThread, rc::autoreleasepool, runtime::AnyObject};
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_core_foundation::CGSize;
    use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
    use objc2_quick_look_thumbnailing::{
        QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes, QLThumbnailGenerator,
        QLThumbnailRepresentation,
    };

    /// How long to wait for the system. A picture takes about 10 ms. A file kept in the cloud and not downloaded
    /// can take much longer, and the row should not wait for it.
    const WAIT: Duration = Duration::from_secs(3);

    pub fn png(path: &Path, points: f64, scale: f64) -> Option<Vec<u8>> {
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
                    // The best there is: a real preview where the system can make one, the kind's icon otherwise.
                    QLThumbnailGenerationRequestRepresentationTypes::All,
                )
            };
            // As Finder draws it: a page with its shadow, a photo with round corners, in a square of its own.
            // Safe: a plain setter.
            unsafe { request.setIconMode(true) };

            // What macOS calls when the picture is ready, or when there is none.
            let ready = RcBlock::new(move |picture: *mut QLThumbnailRepresentation, _error: *mut NSError| {
                // Safe: the pointer is null or a picture that lives until this call returns, and it is not kept.
                let png = unsafe { picture.as_ref() }.and_then(encode);
                // Nobody listens any more when the wait was too long. That is fine.
                let _ = answer.send(png);
            });
            // Safe: the request and the block both live until the call returns, and macOS keeps its own copy of
            // the block for later.
            unsafe {
                QLThumbnailGenerator::sharedGenerator()
                    .generateBestRepresentationForRequest_completionHandler(&request, &ready);
            }
            Some(())
        })?;

        answered.recv_timeout(WAIT).ok().flatten()
    }

    /// A picture from Quick Look as the bytes of a PNG file.
    fn encode(picture: &QLThumbnailRepresentation) -> Option<Vec<u8>> {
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
