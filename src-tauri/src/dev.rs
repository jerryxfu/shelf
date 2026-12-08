//! A way to drive the app from a script while testing, where no mouse is at hand. Built only with
//! `--features dev-control`, so it is never in a normal build.
//!
//! One command per line on standard input: `show`, `hide`, `toggle`, `state`, `quit`, and `eval <script>`, which runs
//! a script in the panel's page. `pointer` is the pointer coming over the panel, as macOS says it.
//! For the button that adds the files open in an Office app: `office <app>`, `office-answer <files>`,
//! `office-cloud <folder>` and `office-script <app>` stand in for the app in front, its answer and the OneDrive
//! folders. `front-news` is another app coming to the front, as macOS says it. A test build never asks a real app.
//! For the settings window: `settings` opens it, `settings <page>` opens it on a page,
//! `close-settings` closes it, `eval-settings <script>` runs a script in its page, and `cancel-picker` cancels the
//! folder picker that hangs from it. `observe-panel` watches a property of the panel's window, as macOS does at times,
//! and `unobserve-panel` stops: for testing that a watched panel is hidden and not destroyed. `state` says which modules run, what their list commands answer, and what can
//! be read of the panel, the settings window (with whether Shelf is the app in front, and the pointer's shape) and
//! the tray. A script answers by emitting a `dev-log` event, printed here on standard output:
//!
//! ```text
//! eval window.__TAURI_INTERNALS__.invoke("plugin:event|emit", {event: "dev-log", payload: document.title})
//! ```
//!
//! Two things learned the hard way:
//!
//! - Scripts share the page's global scope: wrap one that declares names in `(() => { ... })()`, or the next script
//!   that declares the same name fails without a word.
//! - Never send pointer events to a shelf row from a script. They start a real drag of a real file with no button
//!   held, which then waits for the next mouse event and drops wherever the pointer is. The page's call to the core
//!   cannot be intercepted to prevent it (`__TAURI_INTERNALS__.invoke` is read-only).
//!
//! `pnpm tauri dev` does not pass standard input on to the app: run the built binary itself, with `pnpm dev` running
//! for a debug build.
//!
//! Set `SHELF_DATA_DIR` to a scratch folder and Shelf keeps its settings and its action log there, not in the real
//! place. Do that for any test that changes them.

use std::{io::BufRead, path::PathBuf};

use tauri::{AppHandle, Listener, Manager};

use crate::{
    modules::{ai, shelf, sift},
    notify, panel, settings_window,
};

/// The folder named by `SHELF_DATA_DIR`, if it is set.
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("SHELF_DATA_DIR").map(PathBuf::from)
}

pub fn start(app: &AppHandle) {
    app.listen("dev-log", |event| println!("[dev-log] {}", event.payload()));

    let app = app.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || run(&handle, line.trim()));
        }
    });
}

fn run(app: &AppHandle, line: &str) {
    let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
    match command {
        "show" => panel::show(app),
        "hide" => panel::hide(app),
        "toggle" => panel::toggle(app),
        "state" => println!(
            "[dev] {}\n[dev] {}\n[dev] ai module: {}\n[dev] {}\n[dev] {}\n[dev] menu says {:?}\n[dev] {}",
            shelf_state(app),
            sift_state(app),
            if ai::is_running(app) { "runs" } else { "off" },
            state(app),
            settings_state(app),
            crate::tray::toggle_label(app),
            tray_state(app)
        ),
        // The tray alone: `state` asks Sift for its list, and that look sets the dot.
        "tray" => println!("[dev] {}", tray_state(app)),
        // Notifications. Each step is said on a `[notify]` line. Only an app bundle really posts.
        "notify-state" => {
            // Not on the main thread: it waits for the system's answer.
            std::thread::spawn(|| println!("[notify] state: {:?}", notify::state()));
        }
        "notify-test" => notify::post(&notify::Notice {
            id: "shelf-test".to_owned(),
            title: "A test from Shelf".to_owned(),
            body: "This is what a notification looks like.".to_owned(),
            button: None,
        }),
        // `notify-click <name>` is a click on the notification, `notify-click <name>|<action>` one on its button.
        "notify-click" => match rest.rsplit_once('|') {
            Some((id, action)) => notify::click(id, notify::Click::Button(action.to_owned())),
            None => notify::click(rest, notify::Click::Notice),
        },
        // The pointer comes over the panel, as macOS would say it: the page then looks at the shelf's files again.
        #[cfg(target_os = "macos")]
        "pointer" => println!("[dev] the panel's watcher heard it: {}", panel::pointer_enters(app)),
        // The Office app Shelf takes to be in front: `office PowerPoint`, `office Word`, `office Excel`. With
        // `office none`, it looks at the real one again.
        "office" => {
            let front = shelf::office::App::named(rest);
            shelf::office::stand_in::set_front(front);
            shelf::front_changed(app);
            println!("[dev] in front: {:?}", shelf::office::in_front());
        }
        // Another app comes to the front, as macOS would say it: the page then asks which Office app is in front.
        #[cfg(target_os = "macos")]
        "front-news" => shelf::office::news(),
        // What that app answers when asked for its open files: `a|b|c`, `!denied` or `!hung`.
        "office-answer" => shelf::office::stand_in::set_answer(rest),
        // The folder that stands in for `~/Library/CloudStorage`.
        "office-cloud" => shelf::office::stand_in::set_cloud(PathBuf::from(rest)),
        // The AppleScript the plain build runs for an app. Printed only: a test build asks no real app.
        "office-script" => match shelf::office::App::named(rest) {
            Some(office) => println!("[dev] {}", office.script().replace('\n', "\n[dev] ")),
            None => println!("[dev] no such app: {rest}"),
        },
        "quit" => app.exit(0),
        "eval" => eval(app, panel::LABEL, rest),
        "settings" => {
            // Not on the main thread, as for the tray menu's entry.
            let (app, page) = (app.clone(), rest.to_owned());
            std::thread::spawn(move || settings_window::open(&app, (!page.is_empty()).then_some(page.as_str())));
        }
        "close-settings" => {
            if let Some(window) = app.get_webview_window(settings_window::LABEL) {
                let _ = window.close();
            }
        }
        "eval-settings" => eval(app, settings_window::LABEL, rest),
        "cancel-picker" => cancel_picker(app),
        "observe-panel" => observe_panel(app, true),
        "unobserve-panel" => observe_panel(app, false),
        "" => return,
        other => {
            println!("[dev] unknown command: {other}");
            return;
        }
    }
    println!("[dev] done: {command}");
}

/// Runs a script in the page of the window with this label.
fn eval(app: &AppHandle, label: &str, script: &str) {
    match app.get_webview_window(label) {
        Some(window) => {
            if let Err(error) = window.eval(script) {
                println!("[dev] eval failed: {error}");
            }
        }
        None => println!("[dev] the {label} window is not open"),
    }
}

/// Whether the Shelf module runs, and what its `shelf_items` command answers: the names of the rows with no group,
/// then each group, or the error it gives when the module is off. The command is called here as a plain function,
/// with no page in between, so this works with the panel closed.
fn shelf_state(app: &AppHandle) -> String {
    let answer = shelf::commands::shelf_items(app.clone()).map(|shelf| {
        // A row whose file is gone has "(missing)" after its name.
        let mut lines = Vec::new();
        for item in &shelf.items {
            lines.push(format!("{}{}", item.name, if item.missing { " (missing)" } else { "" }));
        }
        // A group is its name, "(folded)" if it is, and its rows in brackets.
        for group in &shelf.groups {
            let rows = group
                .items
                .iter()
                .map(|item| format!("{}{}", item.name, if item.missing { " (missing)" } else { "" }));
            let folded = if group.folded { " (folded)" } else { "" };
            lines.push(format!(
                "{}{folded} [{}]",
                group.name,
                rows.collect::<Vec<_>>().join(", ")
            ));
        }
        lines
    });
    let runs = if shelf::is_running(app) {
        "running"
    } else {
        "not running"
    };
    format!("shelf module: {runs}, shelf_items answers {answer:?}")
}

/// Whether the Sift module runs, what its `sift_list` command answers, in short, and the folder it watches. It looks
/// at the folders, as the view does.
fn sift_state(app: &AppHandle) -> String {
    use sift::commands::sift_list;

    let answer = match sift_list(app.clone()).map(serde_json::to_value) {
        Ok(Ok(listing)) if listing["state"] == "ready" => {
            let names = |rows: &serde_json::Value| -> Vec<String> {
                let rows = rows.as_array().into_iter().flatten();
                rows.filter_map(|row| Some(row["name"].as_str()?.to_owned())).collect()
            };
            format!(
                "Ok(ready, new {:?}, older {:?})",
                names(&listing["fresh"]),
                names(&listing["older"])
            )
        }
        Ok(Ok(stuck)) => format!("Ok(stuck, {}, in settings {})", stuck["message"], stuck["inSettings"]),
        Ok(Err(error)) => format!("an answer that cannot be written as JSON: {error}"),
        Err(error) => format!("Err({error:?})"),
    };
    let runs = if sift::is_running(app) {
        "running"
    } else {
        "not running"
    };
    format!(
        "sift module: {runs}, sift_list answers {answer}, watching {:?}",
        sift::watching(app)
    )
}

/// What can be read of the panel without clicking it.
#[cfg(target_os = "macos")]
fn state(app: &AppHandle) -> String {
    use tauri_nspanel::{
        ManagerExt,
        objc2::MainThreadMarker,
        objc2_app_kit::{NSApplication, NSWindowStyleMask},
    };

    let Ok(panel) = app.get_webview_panel(panel::LABEL) else {
        return "panel: closed".into();
    };
    let native = panel.as_panel();
    let frame = native.frame();
    let app_active = MainThreadMarker::new().map(|main| NSApplication::sharedApplication(main).isActive());

    // A panel that macOS has watched is hidden and not destroyed (`panel.rs`).
    let open = if panel::is_open(app) { "open" } else { "kept hidden" };

    format!(
        "panel: {open}, class {}, visible {}, non-activating {}, key {}, can become key {}, floating {}, level {}, \
         frame {}x{} at {},{}, app active {:?}",
        native.class().name().to_string_lossy(),
        panel.is_visible(),
        native.styleMask().contains(NSWindowStyleMask::NonactivatingPanel),
        native.isKeyWindow(),
        panel.can_become_key_window(),
        panel.is_floating_panel(),
        native.level(),
        frame.size.width,
        frame.size.height,
        frame.origin.x,
        frame.origin.y,
        app_active,
    )
}

#[cfg(not(target_os = "macos"))]
fn state(app: &AppHandle) -> String {
    format!("panel: {}", if panel::is_open(app) { "open" } else { "closed" })
}

/// What can be read of the settings window without clicking it. `sheet` says whether something hangs from its title
/// bar, as the folder picker does.
fn settings_state(app: &AppHandle) -> String {
    let Some(window) = app.get_webview_window(settings_window::LABEL) else {
        return "settings: closed".into();
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size().map(|size| size.to_logical::<f64>(scale));
    #[cfg(target_os = "macos")]
    let sheet = window.ns_window().ok().map(|native| {
        // SAFETY: Tauri gives the window's own `NSWindow`, which lives as long as `window`, and this runs on the
        // main thread.
        let native = unsafe { &*native.cast::<tauri_nspanel::objc2_app_kit::NSWindow>() };
        native.attachedSheet().is_some()
    });
    #[cfg(not(target_os = "macos"))]
    let sheet = None::<bool>;
    format!(
        "settings: open, size {size:?}, focused {:?}, resizable {:?}, sheet {sheet:?}, app active {:?}, pointer {}",
        window.is_focused(),
        window.is_resizable(),
        app_active(),
        pointer()
    )
}

/// Cancels the folder picker that hangs from the settings window, as its Cancel button does.
#[cfg(target_os = "macos")]
fn cancel_picker(app: &AppHandle) {
    use tauri_nspanel::{
        objc2::{msg_send, runtime::AnyObject},
        objc2_app_kit::NSWindow,
    };

    let window = app.get_webview_window(settings_window::LABEL);
    let Some(native) = window.and_then(|window| window.ns_window().ok()) else {
        return;
    };
    // SAFETY: Tauri gives the window's own `NSWindow`, and this runs on the main thread. The sheet is the system's
    // picker, which has a `cancel:` action.
    unsafe {
        let native = &*native.cast::<NSWindow>();
        if let Some(sheet) = native.attachedSheet() {
            let _: () = msg_send![&*sheet, cancel: std::ptr::null::<AnyObject>()];
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn cancel_picker(_app: &AppHandle) {}

/// Starts or stops watching the title of the panel's window ("key-value observing"). Once it was watched, `state`
/// gives the window's class as `NSKVONotifying_ShelfPanel`.
#[cfg(target_os = "macos")]
fn observe_panel(app: &AppHandle, on: bool) {
    use tauri_nspanel::{
        ManagerExt,
        objc2::{msg_send, rc::Retained, runtime::NSObject},
        objc2_foundation::ns_string,
    };

    // One watcher for the life of the app. It is never told anything: the title does not change.
    thread_local! {
        static WATCHER: Retained<NSObject> = NSObject::new();
    }
    let Ok(panel) = app.get_webview_panel(panel::LABEL) else {
        println!("[dev] the panel is not there");
        return;
    };
    let native = panel.as_panel();
    WATCHER.with(|watcher| {
        // SAFETY: both are objects that live through the call, on the main thread, and these are `NSObject`'s own
        // methods for watching a property and for stopping.
        unsafe {
            if on {
                let _: () = msg_send![
                    native,
                    addObserver: &**watcher,
                    forKeyPath: ns_string!("title"),
                    options: 0usize,
                    context: std::ptr::null_mut::<std::ffi::c_void>(),
                ];
            } else {
                let _: () = msg_send![native, removeObserver: &**watcher, forKeyPath: ns_string!("title")];
            }
        }
    });
}

#[cfg(not(target_os = "macos"))]
fn observe_panel(_app: &AppHandle, _on: bool) {}

/// Whether the system shows the tray icon, and where.
#[cfg(target_os = "macos")]
fn tray_state(app: &AppHandle) -> String {
    use tauri_nspanel::objc2::MainThreadMarker;

    let Some(tray) = app.tray_by_id(crate::tray::TRAY) else {
        return "tray: none".into();
    };
    let native = tray.with_inner_tray_icon(|inner| {
        let item = inner.ns_status_item()?;
        let button = item.button(MainThreadMarker::new()?)?;
        Some(format!(
            "visible {}, length {}, button has a window {}, button frame {:?}, template {:?}",
            item.isVisible(),
            item.length(),
            button.window().is_some(),
            button.frame(),
            button.image().map(|image| image.isTemplate()),
        ))
    });
    format!(
        "tray: dot {}, rect {:?}, native {native:?}",
        crate::tray::is_marked(app),
        tray.rect()
    )
}

#[cfg(not(target_os = "macos"))]
fn tray_state(app: &AppHandle) -> String {
    format!(
        "tray: dot {}, rect {:?}",
        crate::tray::is_marked(app),
        app.tray_by_id(crate::tray::TRAY).map(|tray| tray.rect())
    )
}

/// Whether Shelf is the app in front, the one the keyboard goes to.
#[cfg(target_os = "macos")]
fn app_active() -> Option<bool> {
    use tauri_nspanel::{objc2::MainThreadMarker, objc2_app_kit::NSApplication};

    MainThreadMarker::new().map(|main| NSApplication::sharedApplication(main).isActive())
}

#[cfg(not(target_os = "macos"))]
fn app_active() -> Option<bool> {
    None
}

/// The shape Shelf last gave the pointer: what a page asks for with `cursor` only counts once it shows here.
#[cfg(target_os = "macos")]
fn pointer() -> &'static str {
    use tauri_nspanel::objc2::{class, msg_send, runtime::AnyObject};

    // SAFETY: class methods of `NSCursor` that take nothing and give back an object the system keeps.
    unsafe {
        let now: *mut AnyObject = msg_send![class!(NSCursor), currentCursor];
        let arrow: *mut AnyObject = msg_send![class!(NSCursor), arrowCursor];
        let text: *mut AnyObject = msg_send![class!(NSCursor), IBeamCursor];
        let open: *mut AnyObject = msg_send![class!(NSCursor), openHandCursor];
        let closed: *mut AnyObject = msg_send![class!(NSCursor), closedHandCursor];
        match now {
            now if now == arrow => "arrow",
            now if now == text => "text",
            now if now == open => "open hand",
            now if now == closed => "closed hand",
            _ => "another",
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn pointer() -> &'static str {
    "not read"
}
