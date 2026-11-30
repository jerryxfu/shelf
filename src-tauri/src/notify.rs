//! System notifications: a banner with a title, a line of text and, if wanted, one button. A module posts one, and
//! is told when the person clicks it.
//!
//! On macOS this is Apple's `UNUserNotificationCenter`. Three things to know about it:
//!
//! - **Only an app bundle may post.** In a bare program, as under `pnpm tauri dev`, asking macOS for its
//!   notification centre ends the program. So everything here first checks for a bundle, and does nothing without
//!   one.
//! - **The bundle must be signed as a whole,** with or without a certificate. `tauri.conf.json` asks the build for
//!   that. Otherwise macOS refuses, and does not even ask the person.
//! - **macOS asks the person once.** Until they answer, and if they say no, nothing shows.
//!
//! A click on a notification brings Shelf to the front: macOS decides that. A click on its button does not.
//!
//! On Windows nothing is posted yet.
//!
//! With the test aid, each step is said on standard output, on a line that starts with `[notify]`.

/// A notification to post.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    /// Its name, for the module to know it by when it is clicked. A later one with the same name takes its place.
    pub id: String,
    pub title: String,
    pub body: String,
    pub button: Option<Button>,
}

/// The button of a notification. It shows when the pointer is over the notification.
#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    /// What the button does, for the module to tell its buttons apart.
    pub action: &'static str,
    /// What it says.
    pub title: String,
}

/// What the person clicked.
// Only macOS makes these so far.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub enum Click {
    /// The notification itself. Shelf is the app in front after it.
    Notice,
    /// Its button, by the button's `action`.
    Button(String),
}

/// Whether Shelf may post, for the settings window to say.
// Only macOS makes these so far.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Allowed,
    /// The person has not been asked yet, or has not answered.
    NotAsked,
    /// The person said no, here or in the system's settings.
    Denied,
    /// This build cannot post at all: it is not an app bundle, or this is not macOS.
    Unavailable,
}

/// What to call when a notification is clicked: with the notification's name, and what was clicked.
type Listener = Box<dyn Fn(&str, Click) + Send + Sync>;

static LISTENER: std::sync::OnceLock<Listener> = std::sync::OnceLock::new();

/// Has `listener` told of every click, from now on. To call once, when Shelf starts: macOS may hand over a click
/// made while Shelf was not running. The listener is called away from the main thread.
pub fn listen(listener: impl Fn(&str, Click) + Send + Sync + 'static) {
    if LISTENER.set(Box::new(listener)).is_ok() {
        platform::listen();
    }
}

/// Asks the person whether Shelf may post, if macOS has not asked them yet.
pub fn ask() {
    platform::ask();
}

/// Posts a notification, with no sound. Nothing happens when Shelf may not post.
pub fn post(notice: &Notice) {
    trace(|| match &notice.button {
        Some(button) => format!(
            "post {}: {} | {} | [{}]",
            notice.id, notice.title, notice.body, button.title
        ),
        None => format!("post {}: {} | {}", notice.id, notice.title, notice.body),
    });
    platform::post(notice);
}

/// Takes notifications away, from the screen and from Notification Centre, by name.
pub fn remove(ids: &[String]) {
    if !ids.is_empty() {
        trace(|| format!("remove {}", ids.join(", ")));
        platform::remove(ids);
    }
}

/// Whether Shelf may post. Asks macOS, and waits for its answer for a moment: call it away from the main thread.
pub fn state() -> State {
    platform::state()
}

/// Tells the listener of a click, as macOS would. For the test aid: nobody can click a notification from a script.
#[cfg(feature = "dev-control")]
pub fn click(id: &str, click: Click) {
    clicked(id.to_owned(), click);
}

// Only macOS calls it so far.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn clicked(id: String, click: Click) {
    trace(|| format!("clicked {id}: {click:?}"));
    if let Some(listener) = LISTENER.get() {
        // Not on the thread macOS calls on: the listener may move a file.
        std::thread::spawn(move || listener(&id, click));
    }
}

/// Says a step on standard output, in a build with the test aid. Nothing otherwise.
fn trace(line: impl FnOnce() -> String) {
    #[cfg(feature = "dev-control")]
    println!("[notify] {}", line());
    #[cfg(not(feature = "dev-control"))]
    let _ = line;
}

// The calls into macOS are marked `unsafe` where Rust cannot check them. Each is used as Apple documents it.
#[cfg(target_os = "macos")]
mod platform {
    use std::{
        ptr::NonNull,
        sync::{Mutex, OnceLock, mpsc},
        time::Duration,
    };

    use block2::RcBlock;
    use objc2::{
        AnyThread, define_class, msg_send,
        rc::Retained,
        runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    };
    use objc2_foundation::{NSArray, NSBundle, NSError, NSSet, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
        UNNotificationAction, UNNotificationActionOptions, UNNotificationCategory, UNNotificationCategoryOptions,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse, UNNotificationSettings,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use super::{Button, Click, Notice, State, clicked, trace};

    /// What macOS calls a click on the notification itself, and what it calls closing it.
    const CLICKED: &str = "com.apple.UNNotificationDefaultActionIdentifier";
    const CLOSED: &str = "com.apple.UNNotificationDismissActionIdentifier";

    /// How long to wait for macOS to say whether Shelf may post. It answers in a few milliseconds.
    const WAIT: Duration = Duration::from_secs(1);

    define_class!(
        // What macOS tells when a notification is about to show, and when the person clicks one.
        //
        // Safe: `NSObject` asks nothing of a class built on it, and this one holds no values of its own.
        #[unsafe(super(NSObject))]
        #[name = "ShelfNotificationListener"]
        struct Listener;

        unsafe impl NSObjectProtocol for Listener {}

        unsafe impl UNUserNotificationCenterDelegate for Listener {
            // Without this, macOS shows no banner while Shelf is the app in front.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                answer: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                answer.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &block2::DynBlock<dyn Fn()>,
            ) {
                let id = response.notification().request().identifier().to_string();
                match response.actionIdentifier().to_string().as_str() {
                    CLICKED => clicked(id, Click::Notice),
                    CLOSED => {}
                    button => clicked(id, Click::Button(button.to_owned())),
                }
                done.call(());
            }
        }
    );

    pub fn listen() {
        let Some(center) = center() else {
            return;
        };
        // Safe: a plain `init` on a new object of a class with no values of its own.
        let listener: Retained<Listener> = unsafe { msg_send![Listener::alloc(), init] };
        center.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
        // Never released: macOS only borrows it, for as long as Shelf runs.
        std::mem::forget(listener);
    }

    pub fn ask() {
        if let Some(center) = center() {
            let asked = RcBlock::new(|granted: Bool, error: *mut NSError| {
                trace(|| format!("permission: granted {}, {}", granted.as_bool(), said(error)));
            });
            center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &asked);
        }
    }

    pub fn post(notice: &Notice) {
        let Some(center) = center() else {
            trace(|| "not posted: this build is not an app bundle".to_owned());
            return;
        };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&notice.title));
        content.setBody(&NSString::from_str(&notice.body));
        if let Some(button) = &notice.button {
            content.setCategoryIdentifier(&NSString::from_str(&kind_with(&center, button)));
        }
        // No trigger: it shows at once. No sound is set, so it makes none.
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(&notice.id),
            &content,
            None,
        );

        // Asking again is how to find out that the person has said yes. macOS only puts the question once. It
        // answers later, on a thread of its own, and the notification is posted from there.
        let id = notice.id.clone();
        let asked = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            if !granted.as_bool() {
                trace(|| format!("not posted {id}: not allowed, {}", said(error)));
                return;
            }
            let id = id.clone();
            let posted = RcBlock::new(move |error: *mut NSError| trace(|| format!("posted {id}: {}", said(error))));
            UNUserNotificationCenter::currentNotificationCenter()
                .addNotificationRequest_withCompletionHandler(&request, Some(&posted));
        });
        center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &asked);
    }

    pub fn remove(ids: &[String]) {
        if let Some(center) = center() {
            let ids: Vec<_> = ids.iter().map(|id| NSString::from_str(id)).collect();
            center.removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&ids));
        }
    }

    pub fn state() -> State {
        let Some(center) = center() else {
            return State::Unavailable;
        };
        // macOS answers later, on a thread of its own. A channel carries the answer back to this one.
        let (answer, answered) = mpsc::channel();
        let settings = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // Safe: macOS hands over settings that live until this call returns.
            let _ = answer.send(unsafe { settings.as_ref() }.authorizationStatus());
        });
        center.getNotificationSettingsWithCompletionHandler(&settings);
        match answered.recv_timeout(WAIT) {
            Ok(UNAuthorizationStatus::Denied) => State::Denied,
            Ok(UNAuthorizationStatus::NotDetermined) | Err(_) => State::NotAsked,
            Ok(_) => State::Allowed,
        }
    }

    /// macOS's notification centre, when Shelf runs from an app bundle. `None` for the bare program that
    /// `cargo build` makes: there, asking for the centre ends the program.
    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        static IN_A_BUNDLE: OnceLock<bool> = OnceLock::new();
        let in_a_bundle = *IN_A_BUNDLE.get_or_init(|| {
            let bundle = NSBundle::mainBundle();
            bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
        });
        in_a_bundle.then(UNUserNotificationCenter::currentNotificationCenter)
    }

    /// The name of the kind of notification that has this button. macOS wants every kind, with its button, named
    /// ahead: a button's words belong to the kind, not to one notification. So each new button is a new kind, and
    /// macOS is given the whole list again.
    fn kind_with(center: &UNUserNotificationCenter, button: &Button) -> String {
        static KINDS: Mutex<Vec<(String, &'static str, String)>> = Mutex::new(Vec::new());
        let name = format!("{}|{}", button.action, button.title);
        let mut kinds = KINDS.lock().unwrap();
        if !kinds.iter().any(|(kind, ..)| *kind == name) {
            kinds.push((name.clone(), button.action, button.title.clone()));
            let all: Vec<_> = kinds
                .iter()
                .map(|(kind, action, title)| {
                    // A click on the button does not bring Shelf to the front.
                    let action = UNNotificationAction::actionWithIdentifier_title_options(
                        &NSString::from_str(action),
                        &NSString::from_str(title),
                        UNNotificationActionOptions::empty(),
                    );
                    UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                        &NSString::from_str(kind),
                        &NSArray::from_retained_slice(&[action]),
                        &NSArray::new(),
                        UNNotificationCategoryOptions::empty(),
                    )
                })
                .collect();
            center.setNotificationCategories(&NSSet::from_retained_slice(&all));
        }
        name
    }

    /// What macOS said went wrong, in its own words.
    fn said(error: *mut NSError) -> String {
        // Safe: the pointer is null or an error that lives until the call that gave it returns.
        match unsafe { error.as_ref() } {
            Some(error) => format!("error: {}", error.localizedDescription()),
            None => "no error".to_owned(),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::{Notice, State};

    pub fn listen() {}

    pub fn ask() {}

    pub fn post(_notice: &Notice) {}

    pub fn remove(_ids: &[String]) {}

    pub fn state() -> State {
        State::Unavailable
    }
}
