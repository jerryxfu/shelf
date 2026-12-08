//! The panel: a small window that floats above the others. Each module with a view shows in it: the shelf, Sift.
//!
//! It is created when shown and destroyed when hidden, so a hidden panel has no web view: only this process runs.
//! One exception on macOS: a panel that macOS has watched is only hidden, and shown again later. See
//! `platform::destroy`.
//! Everything here must be called on the main thread.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use tauri::{AppHandle, Emitter, LogicalPosition, Manager};

use crate::{
    modules::{shelf, sift},
    tray,
};

pub const LABEL: &str = "shelf";

const WIDTH: f64 = 320.0;
const HEIGHT: f64 = 460.0;
/// Space left between the panel and the tray icon, and between the panel and the screen's edges.
const GAP: f64 = 6.0;

/// Whether the panel is open. Kept here and not asked of Tauri: a window that was just destroyed stays in Tauri's
/// list until the event loop gets to it, so right after hiding it would still count as open.
#[derive(Default)]
pub struct Open(AtomicBool);

/// The tab a module asked the panel to show, by the module's id, until the page takes it.
#[derive(Default)]
pub struct Asked(Mutex<Option<&'static str>>);

/// Sent to the panel when it is open already and is asked to show a tab.
const TAB: &str = "panel-tab";

/// Sent to the panel when the pointer comes over it. On macOS only: see `platform::pointer`.
#[cfg(target_os = "macos")]
const POINTER: &str = "panel-pointer";

/// Opens the panel on a module's tab, or has the open panel show that tab. Sift asks for it when one of its
/// notifications is clicked.
pub fn show_on(app: &AppHandle, tab: &'static str) {
    *app.state::<Asked>().0.lock().unwrap() = Some(tab);
    if is_open(app) {
        // The page then asks which tab, as it does when it starts.
        let _ = app.emit_to(LABEL, TAB, ());
    } else {
        show(app);
    }
}

/// The tab that was asked for, once: after this, the panel opens on the tab used last again.
pub fn take_asked(app: &AppHandle) -> Option<&'static str> {
    app.state::<Asked>().0.lock().unwrap().take()
}

/// For the test aid: the pointer comes over the panel, as macOS would say it. Says whether the panel has a watcher
/// to tell.
#[cfg(all(target_os = "macos", feature = "dev-control"))]
pub fn pointer_enters(app: &AppHandle) -> bool {
    platform::pointer_enters(app)
}

pub fn is_open(app: &AppHandle) -> bool {
    app.state::<Open>().0.load(Ordering::Relaxed)
}

pub fn toggle(app: &AppHandle) {
    if is_open(app) { hide(app) } else { show(app) }
}

/// The name the tray menu gives the panel: the first running module that has a view in it. `None` when no such
/// module runs. The panel then has nothing to show, and it does not open.
pub fn name(app: &AppHandle) -> Option<&'static str> {
    if shelf::is_running(app) {
        Some(shelf::MODULE.name)
    } else if sift::is_running(app) {
        Some(sift::MODULE.name)
    } else {
        None
    }
}

pub fn show(app: &AppHandle) {
    if is_open(app) || name(app).is_none() {
        return;
    }
    match platform::create(app, position(app)) {
        Ok(()) => set_open(app, true),
        Err(error) => eprintln!("could not open the panel: {error}"),
    }
}

pub fn hide(app: &AppHandle) {
    platform::destroy(app);
    set_open(app, false);
}

fn set_open(app: &AppHandle, open: bool) {
    app.state::<Open>().0.store(open, Ordering::Relaxed);
    tray::sync(app);
}

/// Next to the tray icon: under it when the icon is in the top half of its screen (the macOS menu bar), above it
/// otherwise (the Windows taskbar), and always whole on that screen. `None` leaves the placement to the system.
fn position(app: &AppHandle) -> Option<LogicalPosition<f64>> {
    let icon = tray::rect(app)?;
    let icon_at = icon.position.to_physical::<f64>(1.0);
    let icon_size = icon.size.to_physical::<f64>(1.0);
    // The screen the icon is on. Not `monitor_from_point`: on macOS it compares against the screens in points, and
    // the icon's place is in pixels, so on a Retina screen it finds nothing.
    let monitor = app.available_monitors().ok()?.into_iter().find(|monitor| {
        let x = icon_at.x - f64::from(monitor.position().x);
        let y = icon_at.y - f64::from(monitor.position().y);
        (0.0..f64::from(monitor.size().width)).contains(&x) && (0.0..f64::from(monitor.size().height)).contains(&y)
    })?;

    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (left, top) = (f64::from(area.position.x), f64::from(area.position.y));
    let (right, bottom) = (left + f64::from(area.size.width), top + f64::from(area.size.height));
    let (width, height, gap) = (WIDTH * scale, HEIGHT * scale, GAP * scale);

    let x = icon_at.x + icon_size.width / 2.0 - width / 2.0;
    let y = if icon_at.y < (top + bottom) / 2.0 {
        icon_at.y + icon_size.height + gap
    } else {
        icon_at.y - height - gap
    };
    let x = x.min(right - width - gap).max(left + gap);
    let y = y.min(bottom - height - gap).max(top + gap);

    Some(LogicalPosition::new(x / scale, y / scale))
}

#[cfg(target_os = "macos")]
mod platform {
    use tauri::{
        AppHandle, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewUrl,
        window::{Effect, EffectState, EffectsBuilder},
    };
    use tauri_nspanel::{
        CollectionBehavior, ManagerExt, PanelBuilder, PanelHandle, PanelLevel, StyleMask, tauri_panel,
    };

    use super::{HEIGHT, LABEL, WIDTH};

    #[cfg(feature = "dev-control")]
    pub use pointer::enters as pointer_enters;

    /// The corners' radius. The interface rounds its own corners to match (`$radius` in `src/panel/_frame.scss`).
    const RADIUS: f64 = 12.0;

    // An NSPanel instead of Tauri's NSWindow: with the non-activating style below, a click in the panel does not
    // activate Shelf, so the app in use keeps its menu bar and its place in front. The panel still takes the
    // keyboard when it is clicked, which the field for a group's name needs: `becomes_key_only_if_needed` leaves
    // that to the view under the click, and the web view says it needs the keyboard (`needsPanelToBecomeKey`).
    tauri_panel! {
        panel!(ShelfPanel {
            config: {
                can_become_key_window: true,
                can_become_main_window: false,
                becomes_key_only_if_needed: true,
                is_floating_panel: true
            }
        })
    }

    pub fn create(app: &AppHandle, position: Option<LogicalPosition<f64>>) -> tauri::Result<()> {
        // A panel that was only hidden (see `destroy`) is shown again, with its page loaded anew: as for a new
        // panel, the page starts from nothing and reads everything again.
        if let Ok(panel) = app.get_webview_panel(LABEL) {
            if let Some(window) = app.get_webview_window(LABEL) {
                if let Some(position) = position {
                    let _ = window.set_position(position);
                }
                let _ = window.eval("location.reload()");
            }
            panel.show();
            return Ok(());
        }

        let mut builder = PanelBuilder::<_, ShelfPanel>::new(app, LABEL)
            .url(WebviewUrl::App("index.html".into()))
            .title("Shelf")
            .size(Size::Logical(LogicalSize::new(WIDTH, HEIGHT)))
            .level(PanelLevel::Floating)
            .has_shadow(true)
            .hides_on_deactivate(false)
            // On every desktop, and over an app in full screen.
            .collection_behavior(CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary())
            .add_style_mask(StyleMask::empty().nonactivating_panel())
            .no_activate(true)
            .with_window(|window| {
                window
                    .decorations(false)
                    .resizable(false)
                    // Shown below, once it is a panel.
                    .visible(false)
                    // A panel that is not the key window still gets the first click, not only the second.
                    .accept_first_mouse(true)
                    // The system's own popover material behind the interface, with rounded corners.
                    .transparent(true)
                    .effects(
                        EffectsBuilder::new()
                            .effect(Effect::Popover)
                            .state(EffectState::Active)
                            .radius(RADIUS)
                            .build(),
                    )
            });
        if let Some(position) = position {
            builder = builder.position(Position::Logical(position));
        }

        let panel = builder.build()?;
        pointer::watch(app, &panel);
        // In front of the other windows, without activating Shelf.
        panel.show();
        Ok(())
    }

    /// Tells the page when the pointer comes over the panel. In a module of its own: the names it needs are also
    /// brought in, under the same names, by the plugin that makes the panel.
    mod pointer {
        use std::cell::OnceCell;

        use tauri::{AppHandle, Emitter};
        #[cfg(feature = "dev-control")]
        use tauri_nspanel::ManagerExt;
        use tauri_nspanel::{
            PanelHandle,
            objc2::{
                AnyThread, DefinedClass, define_class, msg_send,
                rc::Retained,
                runtime::{AnyObject, NSObject},
            },
            objc2_app_kit::{NSTrackingArea, NSTrackingAreaOptions},
            objc2_foundation::NSRect,
        };

        use super::super::{LABEL, POINTER};

        define_class!(
            // What macOS tells when the pointer comes over the panel, and when it leaves.
            //
            // Safe: `NSObject` asks nothing of a class built on it. `ivars` is the one value an object of this class
            // holds: a handle on the app, to send the page its event.
            #[unsafe(super(NSObject))]
            #[name = "ShelfPointerWatcher"]
            #[ivars = AppHandle]
            struct PointerWatcher;

            impl PointerWatcher {
                #[unsafe(method(mouseEntered:))]
                fn entered(&self, _event: Option<&AnyObject>) {
                    let _ = self.ivars().emit_to(LABEL, POINTER, ());
                }

                // macOS tells both. An object that could not hear this one would end the app.
                #[unsafe(method(mouseExited:))]
                fn exited(&self, _event: Option<&AnyObject>) {}
            }
        );

        thread_local! {
            /// The one object that hears the pointer, made with the first panel and kept until Shelf quits. It is
            /// only used on the main thread, where panels are made.
            static WATCHER: OnceCell<Retained<PointerWatcher>> = const { OnceCell::new() };
        }

        /// Has macOS say when the pointer comes over the panel, so that the page can look at its files again.
        ///
        /// The page cannot tell by itself: the web view only follows the pointer in the window that has the keyboard,
        /// unless the system's scroll bars are always in sight. The panel seldom has the keyboard: it is used next to
        /// another app. A "tracking area" asks macOS for the same news whichever window has the keyboard.
        pub fn watch(app: &AppHandle, panel: &PanelHandle<tauri::Wry>) {
            let Some(view) = panel.as_panel().contentView() else {
                return;
            };
            // The whole of the view, whatever its size, and whichever app is in front.
            let options = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            WATCHER.with(|watcher| {
                let watcher = watcher.get_or_init(|| {
                    let watcher = PointerWatcher::alloc().set_ivars(app.clone());
                    // SAFETY: `init` is the way to finish making an `NSObject`, and takes nothing.
                    unsafe { msg_send![super(watcher), init] }
                });
                let owner: &AnyObject = watcher;
                // SAFETY: the owner hears both messages a tracking area with these options sends, and lives until
                // Shelf quits.
                let area = unsafe {
                    NSTrackingArea::initWithRect_options_owner_userInfo(
                        NSTrackingArea::alloc(),
                        NSRect::ZERO,
                        options,
                        Some(owner),
                        None,
                    )
                };
                view.addTrackingArea(&area);
            });
        }

        /// For the test aid: tells the watcher that the pointer came over the panel, as macOS would. Says whether the
        /// panel has a watcher to tell.
        #[cfg(feature = "dev-control")]
        pub fn enters(app: &AppHandle) -> bool {
            let Some(view) = (app.get_webview_panel(LABEL).ok()).and_then(|panel| panel.as_panel().contentView())
            else {
                return false;
            };
            for area in view.trackingAreas() {
                let Some(owner) = area.owner() else {
                    continue;
                };
                if owner.class().name() == c"ShelfPointerWatcher" {
                    // SAFETY: the watcher takes this message, and does not look at the event.
                    let _: () = unsafe { msg_send![&*owner, mouseEntered: std::ptr::null::<AnyObject>()] };
                    return true;
                }
            }
            false
        }
    }

    /// Destroys the panel's window. If macOS has watched the window, it is only hidden: see `was_watched`.
    pub fn destroy(app: &AppHandle) {
        let Ok(panel) = app.get_webview_panel(LABEL) else {
            return;
        };
        if was_watched(&panel) {
            panel.hide();
            // The page is loaded anew when the panel shows again. Until then it draws nothing, so that what it
            // showed last does not flash by.
            if let Some(window) = app.get_webview_window(LABEL) {
                let _ = window.eval("document.documentElement.hidden = true");
            }
        } else if let Some(window) = panel.to_window() {
            // Back to a plain window first, so that Tauri can close it as one of its own.
            let _ = window.destroy();
        }
    }

    /// Whether macOS has watched one of the window's properties ("key-value observing") since it became a panel.
    /// It does when Shelf is the app in front, as while the settings window is used: it then follows where the
    /// keyboard goes.
    ///
    /// Such a panel must not be turned back into a plain window. macOS files each watcher under the window's
    /// class. When it later stops watching, it would not find the watcher under the plain class, and that ends
    /// the app with an error (`NSRangeException`). So that panel is kept, hidden, until Shelf quits.
    ///
    /// The sign: macOS gives a watched object a class of its own making, named `NSKVONotifying_` and the real
    /// class's name, and a window keeps it once it has it.
    fn was_watched(panel: &PanelHandle<tauri::Wry>) -> bool {
        let class = panel.as_panel().class().name().to_bytes();
        class.starts_with(b"NSKVONotifying_")
    }
}

// Written from the documentation. It compiles for Windows (`cargo check --target x86_64-pc-windows-msvc`), but it
// has never run: Windows could not be tested on the Mac this was built on.
#[cfg(not(target_os = "macos"))]
mod platform {
    use tauri::{AppHandle, LogicalPosition, Manager, WebviewUrl, WebviewWindowBuilder};

    use super::{HEIGHT, LABEL, WIDTH};

    pub fn create(app: &AppHandle, position: Option<LogicalPosition<f64>>) -> tauri::Result<()> {
        let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
            .title("Shelf")
            .inner_size(WIDTH, HEIGHT)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            // Not focused when it opens, and a click in it does not take the focus (WS_EX_NOACTIVATE on Windows).
            .focused(false)
            .focusable(false);
        if let Some(position) = position {
            builder = builder.position(position.x, position.y);
        }

        builder.build()?;
        Ok(())
    }

    pub fn destroy(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.destroy();
        }
    }
}
