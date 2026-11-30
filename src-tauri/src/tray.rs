//! The tray icon (the menu bar icon on macOS) and its menu.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    AppHandle, Manager, Rect, Wry,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{panel, settings_window};

pub(crate) const TRAY: &str = "main";
const TOGGLE: &str = "toggle";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// The "Show Shelf" / "Hide Shelf" item, kept so that its text can follow the panel. With it, the name it uses.
struct ToggleItem(MenuItem<Wry>, &'static str);

/// Whether the icon has its dot. Kept apart from the icon: a module may ask for the dot before the icon exists.
#[derive(Default)]
pub struct Marked(AtomicBool);

/// The dot's colour where the system draws the icon in its own colours: Shelf's accent blue.
#[cfg(not(target_os = "macos"))]
const DOT: [u8; 3] = [0x0a, 0x84, 0xff];
/// In a template image only the shape counts: macOS draws it in the menu bar's colour.
#[cfg(target_os = "macos")]
const DOT: [u8; 3] = [0, 0, 0];

/// Call it once the modules are started: the menu only has entries for the ones that run.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    // The panel's entry, only when a module shows something in the panel. It is named after that module: "Show
    // Shelf", or "Show Sift" when Sift runs without the shelf.
    if let Some(name) = panel::name(app) {
        let toggle = MenuItem::with_id(app, TOGGLE, toggle_text(false, name), true, None::<&str>)?;
        menu.append_items(&[&toggle, &PredefinedMenuItem::separator(app)?])?;
        app.manage(ToggleItem(toggle, name));
    }
    // Always there: with every module off, this is the way to switch one back on. The shortcut is the usual one for
    // settings. It works while the menu is open.
    menu.append_items(&[
        &MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("CmdOrCtrl+,"))?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, QUIT, "Quit Shelf", true, None::<&str>)?,
    ])?;

    let tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Shelf")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            TOGGLE => panel::toggle(app),
            SETTINGS => {
                // On a thread of its own: this runs on the main thread, where a window must not be made.
                let app = app.clone();
                std::thread::spawn(move || settings_window::open(&app, None));
            }
            QUIT => app.exit(0),
            _ => {}
        });

    let tray = match plain_icon(app) {
        Some(icon) => tray.icon(icon),
        None => tray,
    };
    // macOS draws a template image in the menu bar's own colour, light or dark.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_as_template(true);

    tray.build(app)?;
    // A module that started before the icon existed may have asked for the dot already.
    if app.state::<Marked>().0.load(Ordering::SeqCst) {
        draw(app, true);
    }
    Ok(())
}

/// Puts a dot on the icon, or takes it off. Sift asks for it while a new file waits.
pub fn mark(app: &AppHandle, on: bool) {
    if app.state::<Marked>().0.swap(on, Ordering::SeqCst) != on {
        draw(app, on);
    }
}

/// Whether the icon has its dot, for the test aid.
#[cfg(feature = "dev-control")]
pub fn is_marked(app: &AppHandle) -> bool {
    app.state::<Marked>().0.load(Ordering::SeqCst)
}

/// Gives the icon its picture: the plain one, or the one with the dot. Does nothing while the icon does not exist.
fn draw(app: &AppHandle, marked: bool) {
    let (Some(tray), Some(plain)) = (app.tray_by_id(TRAY), plain_icon(app)) else {
        return;
    };
    let icon = if marked {
        let (width, height) = (plain.width(), plain.height());
        Image::new_owned(with_dot(plain.rgba(), width, height, DOT), width, height)
    } else {
        plain
    };
    // Both at once: on macOS a new picture alone would stop being a template.
    let _ = tray.set_icon_with_as_template(Some(icon), cfg!(target_os = "macos"));
}

/// The icon with no dot: on macOS a template image, elsewhere the app's icon.
#[cfg(target_os = "macos")]
fn plain_icon(_app: &AppHandle) -> Option<Image<'static>> {
    Some(tauri::include_image!("icons/tray-template.png"))
}

#[cfg(not(target_os = "macos"))]
fn plain_icon(app: &AppHandle) -> Option<Image<'static>> {
    app.default_window_icon().map(|icon| icon.clone().to_owned())
}

/// A picture's pixels with a dot in the top right corner, and a clear ring around the dot so that it stands apart
/// from the drawing. `rgba` has four bytes per pixel: red, green, blue, and how opaque it is.
fn with_dot(rgba: &[u8], width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    let side = f64::from(width.min(height));
    // For the 72 pixel icon: a dot 18 pixels across, and a ring of 4.
    let radius = side * 0.125;
    let ring = side * 0.055;
    let (centre_x, centre_y) = (f64::from(width) - radius - 1.0, radius + 1.0);

    let mut pixels = rgba.to_vec();
    for (at, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (at as u32 % width, at as u32 / width);
        let far = (f64::from(x) + 0.5 - centre_x).hypot(f64::from(y) + 0.5 - centre_y);
        // From 1 inside the dot to 0 outside, over one pixel, for a smooth edge. The same for the ring.
        let in_dot = (radius + 0.5 - far).clamp(0.0, 1.0);
        let in_ring = (radius + ring + 0.5 - far).clamp(0.0, 1.0);
        if in_ring == 0.0 {
            continue;
        }
        let drawing = f64::from(pixel[3]) * (1.0 - in_ring);
        if in_dot > 0.0 {
            pixel[..3].copy_from_slice(&colour);
        }
        pixel[3] = drawing.max(255.0 * in_dot).round() as u8;
    }
    pixels
}

/// Makes the menu say what a click will do now. Does nothing when the menu has no entry for the panel.
pub fn sync(app: &AppHandle) {
    if let Some(item) = app.try_state::<ToggleItem>() {
        let _ = item.0.set_text(toggle_text(panel::is_open(app), item.1));
    }
}

/// Where the icon is on screen, for the panel to open next to it. `None` where the system does not say (Linux).
pub fn rect(app: &AppHandle) -> Option<Rect> {
    app.tray_by_id(TRAY)?.rect().ok()?
}

/// What the panel's entry says now, for the test aid to read. `None` when the menu has no such entry.
#[cfg(feature = "dev-control")]
pub fn toggle_label(app: &AppHandle) -> Option<String> {
    app.try_state::<ToggleItem>()?.0.text().ok()
}

fn toggle_text(open: bool, name: &str) -> String {
    format!("{} {name}", if open { "Hide" } else { "Show" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_is_in_the_top_right_corner_with_a_clear_ring_and_the_rest_is_untouched() {
        // A grey square, fully opaque.
        let plain = [90, 90, 90, 255].repeat(72 * 72);
        let marked = with_dot(&plain, 72, 72, [10, 132, 255]);
        let at = |x: usize, y: usize| &marked[(y * 72 + x) * 4..][..4];

        assert_eq!(at(60, 11), [10, 132, 255, 255], "the dot");
        assert_eq!(at(61, 21)[3], 0, "the ring under the dot");
        assert_eq!(at(36, 50), [90, 90, 90, 255], "the drawing");
        assert_eq!(at(60, 40), [90, 90, 90, 255], "below the ring");
    }
}
