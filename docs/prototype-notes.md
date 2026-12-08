# Notes

What is needed to keep building Shelf: how to run it, where things are, what it weighs, how it is tested, the
smaller choices, and what is still open. What Shelf is and what was decided is in the [README](../README.md).
The day-by-day record of what was built and checked, from 25 to 29 Nov 2026, was trimmed from this file on
29 Nov 2026. It is in the repository's history.

All of it was built and measured on a MacBook Pro M5 Pro with macOS 27.2.

## Picking it up again

The project went on stand-by on 1 Dec 2026, in a state that works on macOS.

1. Read the README's status and its [Parked](../README.md#parked) list: what works, and what was left for later.
2. Ask Jerry for what they noted while using the app. That comes before the Parked list.
3. Run the seven checks below. They pass, with 143 tests in the core and 4 in the page.
4. The scripts to test without a mouse are in [scripts/test-aids](../scripts/test-aids/README.md).
5. Before a change to the words of Sift's question, run the trial there, on the small model.

## How to run it

```bash
pnpm install
```

```bash
pnpm tauri dev
```

The first run compiles about 230 Rust crates: 25 seconds on this Mac. After that, a change to Shelf's own code
rebuilds in 2 to 4 seconds. A packaged app:

```bash
pnpm tauri build --bundles app
```

That takes about 50 seconds and writes `src-tauri/target/release/bundle/macos/Shelf.app`. The build folder
(`src-tauri/target`) grows to several GB. `cargo clean` in `src-tauri` empties it.

## A build for friends

```bash
pnpm release:mac
```

That builds `Shelf.app`, signs it with a Developer ID certificate, has Apple notarize it, and packs it in
`src-tauri/target/release/bundle/dmg/Shelf_0.1.0_aarch64.dmg`, 1.9 MB. A friend opens the disk image, drags
Shelf onto Applications, and opens it with a double click. Apple Silicon only. The script is
`scripts/release-mac.sh`. Most of its few minutes are spent waiting for Apple.

- **The plain build is as before.** `tauri.conf.json` keeps `"signingIdentity": "-"`, which needs no
  certificate. The script names the certificate in `APPLE_SIGNING_IDENTITY`, which wins over the file. Tauri
  then signs with the hardened runtime, which is on unless switched off.
- **The script notarizes, not Tauri.** Tauri can, but only from a password or a key in environment variables,
  and then every packaged build goes to Apple. The script calls `notarytool` with a sign-in kept in the keychain.
- **Apple checks twice:** the app, then the disk image. Its answer is stapled to each, so a Mac with no network
  can open them.
- **Set up once on the Mac that builds,** by hand:
  1. A "Developer ID Application" certificate. Only the Account Holder can make one. Xcode's button refused,
     so it was made on developer.apple.com (Certificates, the + button), from a request file made in Keychain
     Access (Certificate Assistant, with no row selected in the list).
  2. A sign-in for Apple's notary service: an App Store Connect API key (Users and Access, Integrations, a team
     key with Developer access), or an app-specific password from account.apple.com.
  3. `xcrun notarytool store-credentials shelf-notary` with `--key <file> --key-id <id> --issuer <id>` for a key,
     or `--apple-id <Apple ID> --team-id <team ID>` for a password. It keeps the sign-in in the keychain, and
     the script only knows the name `shelf-notary`. The keychain cannot be read while the Mac is locked.
- **When the wait for Apple breaks off,** as it does when the Mac sleeps: `pnpm release:mac --no-build` goes
  on with the app as it was built. A new build would be a new app to Apple. The first thing a new certificate
  sends can wait there for hours: Shelf's first took nineteen. After that, a minute or two.
- **Notifications post from the signed app,** and macOS did not ask for the permission again.
- **What the signed app may do** is in `src-tauri/Entitlements.plist`, which `tauri.conf.json` names: Tauri
  hands it to `codesign` in the plain build and in this one. It has one line, for asking another app something
  (Apple events): the hardened runtime refuses that without it. The sentence macOS shows with its question is
  in `Info.plist` (`NSAppleEventsUsageDescription`).
- **To publish:** attach the disk image to a release on GitHub.

## Layout

| Path                              | What it holds                                                             |
|-----------------------------------|---------------------------------------------------------------------------|
| `src/`                            | The interface: React, TypeScript, SCSS, built by Vite. One page for both windows (`main.tsx`) |
| `src/panel/`                      | The panel's frame: the header, the tabs, the themes (`themes.scss`, `theme.ts`), the Shimmer, a file's picture (`Preview.tsx`), which Sift and the shelf share, and the search, which the settings window uses too: its bar and its marks (`Search.tsx`), and which names match (`search.ts`) |
| `src/shelf/`                      | The shelf's view (`ShelfView.tsx`), a row, a group's card, the field for a group's name, the menu (`Menu.tsx`), its calls to the core, which card files are held over (`dropTarget.ts`), and what tells a click from a drag out (`dragOut.ts`) |
| `src/sift/`                       | Sift's view (`SiftView.tsx`, `FileCard.tsx`, and `inView.ts`, which follows the cards in view), and its page of the settings (`SiftSettings.tsx`, `FolderCard.tsx`) |
| `src/settings/`                   | The settings window: its frame, General, Storage, and the small pieces the pages share (`controls.tsx`), with what makes a line known to the search |
| `src/ai/`                         | The AI page of the settings window                                        |
| `src-tauri/src/lib.rs`            | The glue: reads the settings, starts the modules that run, builds the tray |
| `src-tauri/src/modules/mod.rs`    | The list of modules, and which of them run                                |
| `src-tauri/src/modules/shelf/`    | The Shelf module. `items.rs` is the shelf itself: its rows, its groups, and the file they are kept in. `office.rs` asks PowerPoint, Word or Excel which files are open, and finds each on this Mac |
| `src-tauri/src/modules/sift/`     | The Sift module. `listing.rs` is the one to read first: what the view shows and what its buttons do. `folders.rs` reads the list of folders, `order.rs` finds names, `watch.rs` watches the watched folder, `announce.rs` decides what a notification says, `clues.rs` and `guess.rs` are its question for a model, `inside.rs` reads the text in a file, `setup.rs` is its page of the settings |
| `src-tauri/src/modules/ai/`       | The AI module. `model.rs` asks a model a question, `http.rs` sends it, `config.rs` is its part of the settings |
| `src-tauri/src/settings.rs`       | The settings file, and each module's own values in it                     |
| `src-tauri/src/log.rs`            | The action log: move, rename, undo                                        |
| `src-tauri/src/panel.rs`          | The panel's window: create, place, destroy, and on macOS the news that the pointer came over it. One part per system |
| `src-tauri/src/settings_window.rs`| The settings window, General, and the folder picker                       |
| `src-tauri/src/storage.rs`        | Shelf's own files, for the Storage page                                   |
| `src-tauri/src/tray.rs`           | The tray icon and its menu                                                |
| `src-tauri/src/notify.rs`         | System notifications: post one, hear its clicks. macOS only for now       |
| `src-tauri/src/reveal.rs`, `preview.rs`, `theme.rs` | Show in Finder and open a file, a file's picture (macOS only for now), the theme's names |
| `src-tauri/src/dev.rs`            | The test aid, only built with `--features dev-control`                    |
| `scripts/`                        | `release-mac.sh` makes the build for friends. `test-aids/` has the scripts that drive a test build, write down what a model is asked, picture the page, and try the question's wording |

- **Lists live in the Rust core, not in the page.** That is what lets a web view be destroyed while the shelf
  keeps its files.
- **Everything in a module but `mod.rs` and `commands.rs` is plain Rust with unit tests:** no Tauri, no window.
- **A module keeps its own values** under its id in `settings.json`. The core reads and writes them as a piece
  of JSON it does not look into. The module describes them in a type of its own (`Config` in `sift/config.rs`).

## Measurements

Packaged app, 1 Dec 2026, with the three modules on. Memory is what Activity Monitor's "Memory" column shows
(`footprint`), added up over Shelf and the WebKit helper processes that work for it. It was measured on the
packaged app with the test aid, on scratch folders: the plain app would read the real Downloads.

| State                          | Memory    | Processes                                      | Prototype, 25 Nov |
|--------------------------------|-----------|------------------------------------------------|-------------------|
| Started, panel never opened    | **16 MB** | Shelf alone                                    | 15 MB             |
| Panel open, 3 files listed     | **74 MB** | Shelf 26, web content 27, GPU 16, networking 5 | 63 MB             |
| Panel hidden again             | **43 MB** | Shelf 26, GPU 12, networking 5                 | 39 MB             |

- **App size:** `Shelf.app` is 3.8 MB, 1.8 MB zipped (3.3 MB for the prototype). Apple Silicon only.
- **Interface bundle:** 292 KB of JavaScript (89 KB gzipped) and 22 KB of styles. The prototype had 247 KB.
- **Processor when idle, and reopening the panel** (0 %, and about 65 ms from Show to the list being painted):
  measured on the prototype only.
- **Windows installer:** 1.2 MB (built on GitHub, not yet run).

## Libraries

Beyond Tauri itself (2.12.7: Tauri 3 is in alpha, stay on 2 for now).

| Piece                           | Version | For                                      | To know                                         |
|---------------------------------|---------|------------------------------------------|-------------------------------------------------|
| `tauri-plugin-drag`             | 2.1.1   | Dragging files out                       | By CrabNebula, run by Tauri maintainers. Small  |
| `tauri-nspanel`                 | 2.1.1   | A panel that does not take focus (macOS) | One maintainer. Used by several known apps      |
| `rfd`                           | 0.18.0  | The folder picker                        | Added 2 packages. The Tauri dialog plugin adds 3 |
| `notify`                        | 9.0.0   | Watching the watched folder              | Added 4 packages on macOS, 3 on Windows         |
| `objc2-quick-look-thumbnailing` | 0.3.2   | Finder's previews (macOS)                | 9 KB. Only describes macOS's functions to Rust  |
| `objc2-user-notifications`      | 0.3.2   | System notifications (macOS)             | 12 KB. The same. Was in `Cargo.lock` already    |

- **Dragging files in needs no plugin.** Tauri gives the dropped files' paths itself.
- **The AI module adds no library.** The model server is on this machine and speaks plain HTTP, so `http.rs` is
  about 100 lines over Rust's own `TcpStream`: one request, one answer, no `https://`. `reqwest` is named in
  `Cargo.lock` for Linux only. Using it on macOS would add many packages to the app.
- **Reading the text in a file adds none either.** The Word reader is a feature (`NSAttributedString`) of
  `objc2-app-kit`, which was here. PDFKit and Vision, which recognises text, have a library each
  (`objc2-pdf-kit`, `objc2-vision`). `inside.rs` does without: it sends its dozen calls by name, with `msg_send!`.
- **`notify` uses each system's own watcher:** FSEvents on macOS, ReadDirectoryChangesW on Windows. Its four
  packages are `notify`, `notify-types`, `xxhash-rust` and, on macOS, `objc2-core-services`. `Cargo.lock` names
  four more, for Linux and BSD. They are never downloaded here.
- **Why `tauri-nspanel`:** a normal Tauri window on macOS activates the app when clicked, so the app in use
  would lose its menu bar and its focus. Tauri's `focusable(false)` does not prevent that on macOS. Only an
  `NSPanel` with the "non-activating" style does. On Windows the plugin is not used: `focusable(false)` is enough.
- **Its risks:** it swaps the window's class while the app runs, which could break with a Tauri or macOS update.
  It calls one private macOS method, fine outside the Mac App Store.

## Things that needed a workaround, or that bite

1. **Placing the panel under the tray icon.** Tauri's `monitor_from_point` compares in points on macOS while
   the icon's position comes in pixels. `panel.rs` looks through the screens itself.
2. **Tauri keeps a destroyed window in its list for a moment.** So `panel.rs` keeps its own record of whether
   the panel is open. A Hide and a Show in the very same instant still fails to reopen. Only a script is that
   fast.
3. **WebKit helpers stay after the web view is destroyed.** Nothing in Tauri's API ends them.
4. **Drag out offers copy or move, not both.** Shelf uses copy: apps that only accept copies would refuse a move.
5. **The picture under the pointer while dragging must be a PNG you supply.** The file's real icon would need
   native code.
6. **A drag that starts with no mouse button held gets stuck,** and Shelf then has to be killed. A script did it
   once. Fast flicks by hand never did.
7. **If 4, 5 or 6 matter,** the `drag` crate under the plugin is about 250 lines for macOS and 400 for Windows.
   Writing our own is realistic.
8. **Making a window on the main thread can lock the app on Windows,** say Tauri's notes. The settings window
   is made on a thread of its own. On macOS the folder picker must be asked for on the main thread.
9. **An open page does not pick up a change to the interface's code.** Close and open the panel or the window.
10. **macOS protects Downloads and folders kept in the cloud.** `Info.plist` says why Shelf looks there. Under
    `pnpm tauri dev` the question may name the terminal, or not come at all.
11. **pnpm 12 refuses to install while a package's build script is unreviewed.** `pnpm-workspace.yaml` marks
    `@parcel/watcher` (an optional part of Sass) as not allowed.
12. **An invisible 500 by 500 window** belonging to Shelf appears after the first Show and stays. Not looked into.
13. **A panel that macOS has watched cannot be destroyed.** While Shelf is the app in front, as when the
    settings window is used, macOS watches the panel's window to follow the keyboard. Turning that window back
    into a plain one, which destroying needs, then ends the app with an `NSRangeException` a moment later. So
    `panel.rs` only hides such a panel, and shows it again with its page loaded anew. Its web view stays until
    Shelf quits. The sign is the window's class name, which starts with `NSKVONotifying_`. It is a fault in how
    `tauri-nspanel` turns a panel back, not reported to them yet.
14. **A debug build with no dev server shows an empty panel.** Its page comes from `localhost:1420`. A test build
    left running after `pnpm tauri dev` was stopped has an icon in the menu bar and nothing to show.
15. **macOS only lets a sealed app bundle post notifications.** A bare program that asks for the notification
    centre is ended on the spot, so `notify.rs` looks for a bundle first. An app whose signature covers the
    program alone, which is what the build made before, is refused with "UNErrorDomain error 1" and the person
    is never asked. `"signingIdentity": "-"` in `tauri.conf.json` has the build sign the whole bundle, with no
    certificate. The permission held from one build to the next.
16. **A button's words belong to a kind of notification, not to one notification.** macOS wants the kinds named
    ahead. `notify.rs` makes a kind per button text ("Move to Physique") the first time it is used, and gives
    macOS the whole list again.
17. **The page hears no pointer while the panel does not have the keyboard,** which is most of the time: the
    panel is used next to another app. No hover, no `pointerenter`. Seen by hand: the row of a file renamed in
    Finder did not change under the pointer. The reason is from WebKit's source as remembered, not checked: in
    such a window the pointer's moves only reach the scroll bars. A click in the panel gives it the keyboard, and
    hover works from there. So `panel.rs` asks macOS itself for the pointer coming over the panel (a tracking area that is
    always active, with an object of its own to hear it) and tells the page with the `panel-pointer` event.

18. **macOS asks before one app may ask another anything,** once per pair of apps, and remembers a no. Shelf
    asks through `osascript`, and macOS holds the app that started it to account. For the packaged app that
    is Shelf, with its sentence from `Info.plist`: from reading, not seen yet. Under `pnpm tauri dev` it is the terminal the command was
    typed in: the question names that terminal, with no sentence of Shelf's, and does not come at all if that
    terminal was allowed before. To be asked again: `tccutil reset AppleEvents net.jerryxf.shelf`.

## Seen once: the settings window and the keyboard

- **What was seen,** on 28 and 29 Nov 2026, when the window was first built: no caret in the keyword field, and
  no open hand over a card's handle until the first click. The page itself was right each time.
- **It did not come back,** and nobody knows why it happened.
- **How to tell if it does:** the three round buttons are grey while the window does not have the keyboard. The
  test aid's `state` says `app active` and the pointer's shape.

## How it is tested without a mouse

A Claude session on this Mac cannot move the mouse or see the screen. So the app is checked in two halves.

By script:

- **The test aid.** `cargo build --features dev-control` adds commands read from standard input. Run the built
  binary itself (`src-tauri/target/debug/shelf`, with `pnpm dev` serving the page): `pnpm tauri dev` does not
  pass standard input on.
  - For the panel: `show`, `hide`, `toggle`, `eval <script>`. `pointer` is the pointer coming over the panel, as
    macOS says it: the shelf then looks at its files again. `observe-panel` and `unobserve-panel` watch its
    window as macOS does at times (point 13 above).
  - For the settings window: `settings`, `settings <page>`, `close-settings`, `eval-settings <script>`,
    `cancel-picker`.
  - `state` says which modules run, what their lists answer, the folder Sift watches, the menu's text, and for
    each window what can be read of it. `tray` says only whether the icon has its dot: `state` asks Sift for
    its list, and that look sets the dot. `quit` ends the app.
  - For the button that adds the files open in an Office app: `office PowerPoint` (or `Word`, `Excel`) is the
    app Shelf takes to be in front, `office none` the real one again. `office-answer <a>|<b>` is what the app
    answers: paths, web addresses, or a name alone. `office-answer !denied` is a no from macOS, `!hung` an app
    that does not answer. `office-cloud <folder>` stands in for `~/Library/CloudStorage`. `front-news` is
    another app coming to the front, as macOS says it. `office-script Word` prints the AppleScript the plain
    build runs. A test build runs none of them: it never asks a real app, and never looks in the real OneDrive.
  - For notifications: `notify-state` says whether Shelf may post, `notify-test` posts a made-up one, and
    `notify-click <name>` is a click on the notification of that name, `notify-click <name>|<action>` one on its
    button (`sift-move`, `sift-undo`). Every step is said on a `[notify]` line. The plain test build posts
    nothing and says what it would post, which is enough to check Sift's side. To post for real, build
    `Shelf.app` with `pnpm tauri build --bundles app --features dev-control -- --offline` and run
    `Shelf.app/Contents/MacOS/shelf` itself.
  - Give the commands through something that stays open, such as `tail -f` on a file. When standard input
    closes, the app reads no more commands.
- **With a model:** LM Studio open, its server started (Developer tab), and nothing else to set: the scratch
  settings need no `"ai"` part. `state` has a line `ai module: runs` or `off`. A model's guess shows about a
  second after a file arrives or its card comes into view, and half a minute after when the server has to load
  the model first. For "no model", set `"server"` under `"ai"` to an address where nothing listens, such as
  `http://localhost:9`.
- **To see what is asked, and in which order,** put a small server between Shelf and LM Studio that writes each
  question down and passes it on (`scripts/test-aids/proxy.py`), and name it as `"server"`. Cards come into view in the test build as they do
  by hand: scroll the list with `scrollTop`.
- **The first text recognition of a new build takes about 25 seconds.** The system gets its reader ready, once
  for each new program. After that, 0.1 to 0.3 s.
- **A download's address is made up** with `xattr -wx com.apple.metadata:kMDItemWhereFroms <hex>` on a scratch
  file. The hex of a list of two addresses is in the test of `clues.rs`.
- **`SHELF_DATA_DIR`** names a scratch folder for Shelf's own files, in such a build only. Sift is always tested
  on scratch folders with made-up names, never on the real Downloads.
- **Check that the binary has the test aid before running it:** `grep -a -c SHELF_DATA_DIR` on the copy must say
  1. A `pnpm tauri dev` left running in a terminal builds `target/debug/shelf` again at each change, without the
  aid. Such a copy is a plain Shelf: it uses the real settings and looks in the real Downloads.
- **A drop is simulated** where Tauri hands it to the page: `tauri://drag-over` with a `position`, in the page's
  pixels on macOS, and `tauri://drag-drop` with `paths` too, sent to the panel's page with
  `plugin:event|emit_to`. A real drag from Finder is for the hand.
- **Never send pointer events to a shelf row from a script.** It starts a real drag with no button held (point 6
  above). On a folder card's handle they are safe: that drag is the page's own.
- **The search is typed by script as a group's name is:** the bar's value through the input's own setter, then an
  `input` event. A `keydown` made by a script puts the caret in the bar, or empties it for Escape, but writes no
  letter: only a real key does. Real keys were tried on the built page in a Chromium browser, never in the app.
  The settings window's bar is typed the same way, with `eval-settings`.
- **The rest of the Shelf tab takes `click()`:** a row's two buttons, a group's head, the menus, the lines at the
  bottom. A group's name is typed by setting the field's value with the input's own setter, then an `input` event,
  then a `keydown` with Enter or Escape.
- **With the screen asleep or locked the page draws nothing,** and no window takes the keyboard. Lists and
  clicks still work. Anything that moves stays at its first frame: step it with `document.getAnimations()`.
- **The look** is checked on the built page in headless Chrome, with a small script standing in for the core
  (`scripts/test-aids/stub.js`).
  That is Chrome's engine, not the one the app uses on macOS. A headless picture of the Sift tab leaves out the
  summary at the bottom: that view measures the window, and headless Chrome's is not as high as asked for.

The checks, all run from `src-tauri` but the last:

```bash
cargo test --offline
```

```bash
cargo clippy --offline --all-targets -- -D warnings
```

```bash
cargo clippy --offline --all-targets --features dev-control -- -D warnings
```

```bash
cargo clippy --offline --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```

```bash
cargo fmt --check
```

```bash
pnpm type-check
```

```bash
pnpm test
```

- **The Windows linter runs from the Mac.** It links nothing. This Mac has no Windows resource compiler, so a
  stand-in takes its place (`scripts/test-aids/windres-standin.sh`), named in `RC_x86_64_pc_windows_msvc`: it says it is GNU windres when asked with
  `-V`, and writes an empty file at the path after `--output`. It does not cover the test aid.
- **The page has one test file,** for which names the search finds and where its marks fall
  (`src/panel/search.test.ts`). Node runs it as it is: no test library.
- **Tests are few on purpose:** only the ones that protect a real behaviour. 143 today in the core. None needs a
  model: the AI module's tests talk to a small server of their own, on this machine. One of them watches a real
  scratch folder, and takes two seconds.

By hand, by Jerry: anything that needs a real pointer or the eyes. So far: the prototype (25 Nov 2026), the
Sift tab (27 and 28 Nov), the settings window (29 Nov, all eleven points), and the watcher with date added
and the panel's X (29 Nov). What came out of each is built. The AI module (30 Nov) is checked by script only so
far.

## Not checked yet

- **A downloaded copy of the disk image, opened on another Mac.** On this Mac the app and the disk image pass
  `codesign --verify --deep --strict`, `spctl -a -vv` and `xcrun stapler validate`.
- **The AI module, by eye:** the sparkle on a folder button and the one that breathes, the order that waits
  for the pointer to leave, the AI page, and both notifications ("Looks like", "Moved to"). By script, with LM Studio 0.4.28 and its three models on this Mac: a guess from the name, from the
  text and from the download's address, a click on another folder, auto-move with Undo, no server, the
  module off. Also by script: the cards in view asked about first, one at a time, in the list and in the sheet,
  and a guess from the text of a PDF, a scanned PDF, a Word file, a screenshot and a spreadsheet. And on Gemma 4
  E4B: a keyword added with no restart turns "Physique, not sure" into "Mise en forme, sure", and the count on
  the AI page follows a hit, a miss and an Undo.
- **The notarized app with today's code.** The packaged app was built and run by script on 1 Dec 2026, with
  the test aid, on scratch folders: a PDF, a Word file and a scanned PDF were read, "Looks like" was posted for
  each, and Move, Undo and a move by itself worked from the notifications. It was signed as a plain build is,
  with the hardened runtime as the notarized one, but not sent to Apple.
- **Slides, Pages and Keynote files.** Not tried: Finder previews them, so their first page should be read as a
  spreadsheet's is.
- **Another server than LM Studio.** Ollama and llama.cpp speak the same protocol. Neither was tried.
- **Windows,** beyond the linter and a build on GitHub. See [windows-checklist.md](windows-checklist.md).
- **The two questions macOS asks,** about Downloads and about a folder kept in the cloud, in the packaged app.
- **"Use Downloads"** in the settings window, by script: no session reads the real Downloads. The same goes for
  a reset with folders set: after one, the watched folder is Downloads. By script, a reset was only run with no
  folder to list, then the test build was quit.
- **The shelf's rows, by hand:** a click that opens, a drag that does not open, the pictures, and "Could not
  find" after a file is renamed in Finder. By script: the rows after a restart, a file gone and back, a damaged
  list, the Storage page, and the open command on a scratch file.
- **"Add all open in", by hand:** every part that needs a real app. PowerPoint with a file on the Mac, one in
  the school OneDrive and one in the personal one. Word and Excel, whose questions were written from their
  dictionaries and never run. The question from macOS in the packaged app, and a no to it. Whether a new plain
  build is asked about again. By script, with the test aid standing in for the app: the button for each app
  and for none, files added at the end with no group, none twice, a file in a group left there, both shapes of
  address in a scratch OneDrive, "Could not find", a no, an app that does not answer, and nothing open.
- **The shelf's groups, by hand:** typing a name in the panel, "Open all" and "Show in Finder" on real files, a
  drag out of a row in a group, the click that closes a menu, a real drop from Finder on a card, and the look.
  By script: every button and menu, the fold after hide and show, the groups after a restart, a list written
  before there were groups, Undo, "Open all" with every file gone, and files held over and dropped on a card,
  a folded card and the rest of the panel, as Tauri's events.
- **The search, by hand:** a letter typed after a click on a row or on an empty spot, an accent typed in two
  keys, the grey ring, that PowerPoint stays in front while typing, and the look. By script, in the test build:
  the bar on both tabs, words in any order, case and accents, the marks, a folded group, "1 of 3", the numbers
  next to the tabs, "No match on this tab.", the older downloads and the sheet, Escape, and hide and show.
- **The pointer coming over a panel that does not have the keyboard, by hand:** a file renamed in Finder, then
  the pointer over the panel with no click. By script: the news as macOS sends it (`pointer`), and the rows after it.
- **The Reset buttons and "Keep both", by eye.** By script: the core's side of each, and the panel's lines.
- **The watcher on a folder kept in the cloud.** It works on the real Downloads, with a browser's downloads.
- **A file hidden for 6 months coming back.** Unit tested with a made-up clock.
- **Notifications:** the summary for several files and the one for a move that cannot be done, by eye. The
  orange line when macOS says no. What a Focus mode does. By script and by Jerry's hand: Move, Undo, and a click
  that opens the panel on Sift.
- **The dot on the menu bar icon, by eye.** By script: it comes and goes with the new files, and the icon stays a
  template image. On Windows the dot is blue on the app's icon, never seen.
- **The Shimmer and the spinner in the app.** Nothing was slow enough on scratch folders to show them.
- **Hundreds of older downloads.** They are all sent to the page and drawn in the sheet.

## Smaller choices, all open

The panel and the shelf:

- The panel opens under the tray icon every time. Its position is not remembered.
- A click on the tray icon opens the menu. It could toggle the panel directly.
- Drag out copies. The item stays on the shelf afterwards.
- An item whose file is gone stays on the shelf, dimmed, and says "Could not find". The files are looked at again
  when the panel opens, when the tab changes, and when the pointer comes over the panel. On macOS the core says
  when it does (point 17 above). The page's own `pointerenter` stays, for Windows.
- The shelf is kept in `shelf.json`, written at each change: the paths of the rows with no group under `"rows"`,
  and under `"groups"` each group's name, whether it is folded, and its rows. A list written before there were
  groups has `"rows"` alone, and loads. A list that cannot be read is kept as `shelf-old.json`, and the shelf
  starts empty. The Storage page lists the file, with no button.
- A path named twice in the list is one row, at the first place it is named. A file that is in a group is not
  added again by a drop.
- The line with Undo for a removed group lasts until the panel closes, as Sift's lines do. A change to the shelf
  in between leaves it. Only the group removed last can be put back: the core keeps one, until Shelf quits. A
  file of the group that was dropped on the shelf again in between is not put back twice.
- Which card files are held over is asked of the page at each of Tauri's events (`elementFromPoint`, then the
  nearest `data-group`), so it is right with the list scrolled. Tauri calls the place "physical" on both systems.
  On macOS it is in points, the page's own pixels. On Windows the page divides it by the screen's scale: from
  reading, never run.
- Where files held with no group would land lights up, on a shelf that has groups: at the top of the list, the
  rows with no group or the slim strip, which are in sight. With the list scrolled, a strip with the same words,
  as high as a row, pinned to the top of the list. One place at a time.
- The outline for "no group" is the list's on a shelf that has groups, and the panel's own otherwise (no group,
  or the other view). The list's stops under the header and before the scroll bar, so a place that lights up is
  4 from it on the left, on the right and at the top. With the panel's own outline it was 4 on the left and 21
  on the right, where the scroll bar takes 17, and the rows' own ring ran 2 inside it. The rows now light up
  with a tint alone. The page measures the scroll bar when files come over: 0 where it only shows while scrolling.
- The pinned strip is a line of the list with no height, so nothing moves and it has the cards' own edges, clear
  of the scroll bar. It lies over what is under it. A strip that showed at the top of the list too was tried:
  it lay over the slim strip and the top of the first card, and read as the list shifting.
- A drop on a card leaves the card as folded as it was. A move from a row's menu unfolds it.
- "New group…" makes the group at once, named "New group", then asks for its name. With nothing typed it keeps
  that name. For any other group, an empty name changes nothing.
- A row moved into a folded group unfolds it. Two groups can have the same name.
- A menu is drawn by the page, inside the Shelf view (`Menu.tsx`). Under it lies a veil over the view, so the
  click that closes the menu opens no row. Escape, a click in the header and a click in another app close it too.
- In the menu of a row whose file is gone, Open and Show in Finder are greyed, not left out: the groups stay at
  the same place in the menu.
- What did not open is one orange line at the bottom, until the next change or its X: "Could not find" with the
  file's name, and "and 2 more" when there are several. "Open all" opens the files that are there all the same.
- A click on a row opens the file with the system's own command (`open`, Explorer on Windows). A press that moves
  4 pixels is a drag and opens nothing. A row whose file is gone opens nothing.
- The page names a row by its id. The core finds the path, to open the file or to make its picture.
- The panel opens on the tab used last. The page remembers it.
- The search is the page's own: the core does not know of it. The bar hears every key the panel gets
  (`Search.tsx`). For a key that writes, it takes the caret and lets the key through, so the letter is typed as in
  any field, accents in two keys included. A space before any letter is left alone. Backspace reaches the bar too.
- The panel gets the keyboard as it did for a group's name: a click anywhere in it. Nothing was added to the core.
- The search is gone when the panel is hidden. Kept, a panel opened later would hide the file that just arrived.
- When the keyboard goes to another app the caret leaves the bar, and what was typed stays. The next letter
  typed after a click in the panel goes on from there.
- Escape with a menu open closes the menu and leaves the search. In a group's name field it drops the name.
- Where two words of a search are found over the same letters, the letters are marked for the earlier word.
- During a search a group's arrow folds nothing, and the slim strip "Drop files here (ungrouped)" is not drawn.
  A drop still works as before.
- On the Sift tab a search lists the older downloads and the hidden files under the new ones, each under a line
  with its number. The other way was to keep the summary and filter the sheet: a match would then be one click
  away, behind a number. The sheet is not drawn during a search, so a card is in the page once. "Hide all" is
  out of reach then, as "Open all" is.
- A filed line is searched by the name it shows, so by the new name after "Keep both".
- Which app is in front is asked when the panel opens, and each time macOS says another app came to the front
  (`office.rs` listens, and the page hears `shelf-front`). The panel never brings Shelf to the front, with the
  keyboard or without, so the Office app is still in front at the click.
- An Office app may take 30 seconds to answer: the person reads macOS's question in that time. After that the
  line says "PowerPoint did not answer." and a second click asks again. Any other failure: "Could not ask
  PowerPoint." While the app is asked, the button is dimmed and takes no click.
- An app that is not running is not asked: the question itself would start it.
- A personal address is looked for in `OneDrive-Personal` first, a school one in the other OneDrive folders
  first. The file found is taken as the disk spells its path: an address may write an accent or a capital
  another way, and the shelf tells rows apart by their paths, letter for letter.
- What the button says about nothing is two lines: "Already on the shelf." when every open file is there,
  "Nothing to add from Word." when no saved file is open. The line goes when another app comes to the front.
- Word's dictionary says it answers in the old Mac style (`Macintosh HD:Users:sam:essay.docx`). Such an answer
  is read as `/Volumes/Macintosh HD/Users/sam/essay.docx`. From reading, never seen.
- The interface is in English only. The icons are placeholders. There is no ESLint yet.
- The disk image has no picture and no arranged icons. Tauri's own needs Finder to be scripted.

The core:

- A module the settings file does not mention is on, and Shelf adds its line at the next start.
- A settings file that cannot be read gives the defaults for this run. The file is left untouched, and the Sift
  tab and the settings window say what is wrong.
- Each line of the log has `id`, `at`, `module`, `from`, `to`, `reason`, and `undoes` for an undo. Times are in
  universal time, to the second.
- An undo is a line of its own. An action can be undone once, and an undo cannot be undone.
- A line of the log that cannot be read is skipped, never removed.
- A move does not create the folder it moves into. A path that is not valid Unicode is refused.
- On a system that is neither macOS nor Windows, no module runs.

Sift:

- Left out of the files that wait: folders, hidden files, the system's own files, empty files, and downloads in
  progress (`.crdownload`, `.part`, `.partial`, `.download`, `.opdownload`). Firefox keeps an empty file under
  the final name while it downloads.
- A file put aside is known by its name and the moment it arrived, so a later download of the same name shows.
- On macOS that moment is the system's "date added", read with `getattrlist` in `waiting.rs`: a few lines of
  `unsafe` Rust and no library. Where a disk keeps no such date, it is the date the file was made.
- Sift remembers when each file it filed had arrived, until Shelf quits. Undo writes that date back with
  `setattrlist`, since moving the file back would make it "added" just now.
- The page names a file by its name and a folder by the path the core gave. The core checks the path against
  the list as it is at that moment.
- Sift's commands run away from the main thread: a look in a folder can wait on a question from macOS or on a
  slow cloud folder.
- The dot on the tray icon is drawn into the icon's own pixels (`tray.rs`), so there is no second picture to
  keep. It follows each look: Sift's own at the start and at each burst, and the page's after each click. So Sift
  now looks in the watched folder once when Shelf starts.
- A notification is known by a name: `sift-file:` and the file's name, `sift-moved:` and the move's id in the
  action log, `sift-files` for a summary. A later one with the same name takes the place of the earlier.
- What a notification is about is kept until Shelf quits. One clicked after that only opens the panel.
- A move made from a notification is kept for the panel, which asks at each look (`sift_filed_unseen`) and gets
  it once. Undo in the panel takes the "Moved" notification away.
- Every look, Sift's own or the page's, notes the new files as seen. Only a look after a change in the watched
  folder can announce them.
- Sift asks macOS for the permission when it starts with the switch on, and when the switch is turned on.
- The watcher says only "look again", once per burst, to every window (`sift-changed`). The page then asks for
  the list as it does after a click. A change counts when it is about a file the list could show.
- The watcher is put in place when Sift starts, after each change of the settings, and before each look. That
  last one is how a watched folder that was not there gets tried again.
- The reason written in the action log is "You chose" and the folder's own name, not the name on its button.
- "Keep both" tries the file's own name first, then `(1)` to `(99)` before the name's ending. The log refuses a
  name that is taken, so no number is given twice.
- `sift_file` answers with what the filed line shows, and refuses with a line and whether a file of the same
  name is in the way. Only then does the card offer "Keep both".
- A hidden file comes back as an older download, never as a new one. Undo of Hide all brings back what Hide all
  hid, not what was hidden before.
- The summary counts a file under the first folder it names.
- The kind on a card is the end of the file's name, in capitals. Finder's own words would need one more call.
- Previews are asked for at 34 points, as cards come into view, and kept until the panel closes.
- Two paths that lead to the same folder count as two folders. Two folders can have the same name: the tooltip,
  the full path, tells them apart.
- `name` and `keywords` on a line with `inside` are ignored. A card keeps them when it is switched to
  "Folders inside", and finds them again on the way back.
- The sheet paints no background, and the fade is a mask: the window's own material has no one colour to match.
- The accent blue is darker in light mode (`#0071e3`), so that white text on it can be read.

The AI module and Sift's question:

- The module keeps nothing while it runs. Its settings are read at each question, so a change counts at once.
- One kind of request: `POST /v1/chat/completions`, with the answer's shape as a JSON schema, at most 120
  tokens, temperature 0, and `ttl` 300. The list of models is `GET /v1/models`, without the ones whose name has
  "embed" in it.
- A question may wait 120 seconds for its answer, and the list of models 3. A server that is not running
  refuses at once.
- The answer's fields are in this order: reason, subject, folder, sure. A model writes from left to right, so
  it has named the subject before it picks. Sift does not read the subject. `model.rs` writes the request with
  types of its own: `json!` sorts the names in an object by the alphabet, and until 1 Dec 2026 the folder went
  out first.
- The question's words (`TASK` in `guess.rs`) are tried on 45 made-up files (`scripts/test-aids/question`): 14 names, 13 files with their
  text, 18 with a word that means two things, among folders named as Jerry's are. A change to them is worth the
  same trial, on Gemma 4 E4B first: it follows them to the letter. Calling the subject "field" lost 9 files.
  Without "unknown" it made up a subject for a file with no clue.
- A model's answer is read loosely: a number or a folder's name, with or without text around it. Anything
  else is "no guess".
- What a model said is kept until Shelf quits, by the file's name and the moment it arrived. A file put back by
  Undo, or skipped, keeps its answer.
- An answer counts for the folders it was given for: their names, paths and keywords, in the list's order. They
  are kept with the answer as one number (`mark_of` in `listing.rs`). After a change, the old guess goes from
  the card at once and the file is worth asking about again: the sparkle breathes until the new answer. Keeping
  the old guess on the card until then was the other way. Set aside: the model has not seen the folders as they
  are now, and a click in between would write a guess in the log that it never made for them.
- A new order of the list asks again too: the model sees the folders numbered, in that order.
- The line of files to ask about is in the core (`listing.rs`): the cards in view, in the page's order, then
  the files that just arrived. One worker thread (`work` in `mod.rs`) takes the first, asks, and takes the next.
  It starts when a file joins an empty line and ends with the line. The look at start asks about nothing.
- A row says whether it is worth asking about (`ask`): there is a model, the name gives no guess, and it was not
  asked about yet for the folders offered now. The page says which such cards are in view, in one call (`sift_in_view`), once the view has
  stayed the same for 150 ms. The core checks each name again and decides.
- A card that left the view before its turn leaves the line, unless its file just arrived. A fast scroll through
  the sheet asks about the cards it stops on.
- A file the model gave no answer for is asked about again when its card is in view at a look 60 seconds later,
  or at once when the settings name another server or model. After a question with no answer, the files that
  wait leave the line.
- The text in a file: 3,000 letters at most, without empty lines. A PDF's first 5 pages are read at most. A PDF
  with fewer than 20 letters and digits of text is a scan, and is read from its picture. So is a Word file the
  reader refuses.
- The picture of a first page is 2,048 pixels on its longer side: at half of that, small print was read with a
  slip now and then. The picture and its reading may take 60 seconds, for the first reading of a new build.
- No language is named for text recognition: as it comes, it reads French and English, accents included.
- A change of the server's address empties the model's name: it means nothing on another server.
- The download's address loses what follows its `?`, and is cut at 200 letters. On macOS it is read with
  `getxattr` and a few lines that read Apple's binary list, in `clues.rs`: `unsafe` Rust and no library. On
  Windows it is the file's `Zone.Identifier`, written from reading and never run.
- A text file is known by the end of its name (`TEXT_KINDS` in `clues.rs`). 12 KB of it are read.
- The reason in the action log: "You chose English. The model said Histoire: text is about the French
  Revolution" for a click, "The model said Chimie: ..." or "Its name names Chimie" for a file Sift moved by
  itself.
- The count on the AI page reads those reasons (`tally` in `filing.rs`), at each look at the page:
  - A hit: the file went into the model's folder, by a click or by itself, and stayed there.
  - A miss: another folder was chosen, or a file Sift moved by itself was put back.
  - Not counted: a file with no guess, and a click that was undone. What is chosen next counts.
  - A file counts once: after Sift's own move was put back, the click that then moves it is not a second miss.
  - A guess the model was not sure of counts as any other.
- Auto-move only takes the files that just arrived: one that was there when the switch was turned on stays,
  and so does one that Undo brought back.
- The "Try" button asks about `devoir 4 - cinématique.docx` among four made-up folders. It works with both
  modules off.

The settings window:

- It opens on the page that showed last. From the gear with its orange dot, it opens on Sift.
- **A line is known to the search by being drawn.** There is no list of the settings to keep in step. A line is
  written as `<Line name="…" about="…">` inside a `<Section title="…">` (`controls.tsx`), and those words are
  what is searched. A line with a shape of its own calls `useLine` with its words: a folder's card, a theme's
  row. A new setting written this way is searched with nothing more to do.
- While there is a search, or the caret is in the bar, the pages that do not show are drawn too, out of sight:
  that is how their lines are counted. With no search, only the page that shows is drawn and read, as before.
- A folder's name is a field, and a field cannot show marks. While the search has found something in the name,
  it is drawn as words. A click on it gives the field back.
- The page sends the whole list of cards back at each change. Dragging saves once, when the card is let go.
- Keywords for a folder found inside another are a line of their own in `"folders"`, right after the folder it
  is in. With no keyword left, the line goes. Taking the folder of folders off the list takes them too.
- Keywords of a found folder that is gone show as a card of their own, where they can be taken off.
- A folder is written with `~` for the home folder. Downloads is never written as the watched folder.
- The orange dots never show while Sift is off.
- A file that can be cleared is large from 1 MB on (`LARGE` in `storage.rs`), about 5,000 moves in the log. The
  settings file never counts.
- Clearing the action log removes its file, and an open panel drops its "filed" lines. Clearing the list of
  files put aside brings them all back at once.
- A reset renames `settings.json` to `settings-old.json`, in place of the one an earlier reset kept. Sift takes
  the empty settings at once: no folders, Downloads as the watched folder, and a new `since`, so the files that
  were new become older downloads. A module's switch still waits for the next start.
- On macOS the three round buttons are placed by a number (14 and 30 points), worked out from the 44 points the
  page leaves at its top. On Windows the window has the system's title bar.
- The mock-up did not draw three states, built in its orange line and kept by Jerry: settings that cannot be
  read, a watched folder that is gone, and the line for a folder that was refused.

## Known limits

Each is small, and none is half built. What to build next is under Parked in the [README](../README.md#parked).

- **A very small gap in "never overwrite".** The log checks that the destination is free, then renames. A file
  created there by another program in between would be replaced. See the read-up below for the way to close it.
- **A rename that only changes letter case** is refused on a disk that ignores case, the default on both systems.
- **If the log line cannot be written after the move,** the file is moved back. If that fails too, the file
  stays moved and unlogged.
- **Two copies of Shelf running at once** could give two actions the same id. Nothing stops a second copy.
- **A file on the shelf that is renamed or moved is not followed.** Its row says "Could not find" until a file
  is at that path again.
- **On Windows a group's name can probably not be typed, nor a search.** The panel there never takes the focus
  (`focusable(false)` in `panel.rs`). From reading, never run. The search bar shows there all the same. On macOS a click in the panel gives it the
  keyboard without bringing Shelf to the front: the web view asks for it (`needsPanelToBecomeKey`).
- **"Add all open in" only knows a person's own OneDrive.** A file in a SharePoint site or a Teams library has
  another shape of address, and says "Could not find". So does a file opened from a web page.
- **The same file by two paths is two rows.** A file reached through a link to a folder, dropped from Finder,
  and the same file added by the button from its real path are not seen as one.
- **The rows of a group cannot be put in another order,** nor the groups. A row moved to a group goes to its end.
- **Dragging a row out can print `sandbox_extension_consume failed: 1 (Operation not permitted)`** in the
  terminal of a dev run. The file arrives. It is not the row's picture: a zip's picture is made without it. So it
  comes with the drag, from macOS. Not looked into further.
- **The list does not scroll while files are held near its edge.** A card out of sight is reached by scrolling
  first, or the file is dropped with no group and moved from its menu.
- **Moves between disks are refused.** A friend with OneDrive on a second drive would hit it.
- **On Windows, "arrived" is when the file was made.** A file moved into Downloads from elsewhere counts as an
  older download there.
- **A new folder to move into** shows at the next look, not at once: only the watched folder is watched.
- **A folder whose name does not say its subject needs a keyword.** Without one, the small model gives a
  phys-ed course plan to Physique, as "not sure": nothing says that "Mise en forme" is phys-ed. With the keyword
  `éducation physique` on that folder it is right. Showing the model a few file names from each folder did the same in a trial, but
  only when those names said something. Set aside: file names vary too much within a course. Keywords for now.
- **What a model said stays when the model or the server changes,** until Shelf quits. Only a change of the
  folders or of their keywords asks again.
- **On Windows nothing is read inside a PDF or a Word file.** The model has the name, the download's address,
  and plain text files.
- **The AI page does not hear of a change made elsewhere** until the window comes to the front again.
- **The model's reason is in English,** whatever the file's language. The interface is in English only.
- **The count of hits and misses cannot tell a sure guess from one that is not.** The reason in the log does
  not say which it was, and only a sure guess is moved by itself. The smallest change: write "The model said
  Chimie, not sure: ..." for such a guess, and count the two apart. The lines written before would count as sure.
- **Two folders of the same name** count as one in the count: the reason says a folder's own name, not its path.
- **On Windows, a watched folder that is removed and made again** is no longer watched, says `notify`, and
  Sift does not know it. A restart, or a change of the watched folder, watches it again. On macOS the watch
  holds.
- **An Undo the line can no longer honour** (the file was moved on by hand) stays until the panel closes.
- **After Restart, the settings window is closed.** The new process does not know it was asked for.
- **A module's switch needs a restart.**
- **A line of the list written by hand before the folder it is in** is offered at that earlier place, until the
  window saves the list.
- **Two lines for the same folder, written by hand,** are two cards. The window refuses to add a folder twice.
- **The dot on the gear is looked up when the panel opens,** and when a setting changes.
- **The line in `Info.plist` for a folder kept in the cloud** is there from reading, not from a test.

## Read up for what comes next

From web searches on 26 and 29 Nov 2026. None of it has been tried in Shelf, and the library counts are estimates.

- **Notifications on Windows:** `tauri-winrt-notification` 0.8.1 alone is 1 package, 63 KB. Its notes say a
  notification only works for an installed app.
- **Notifications, the way set aside:** the Tauri plugin (2.8.1). On macOS it goes through `notify-rust` and
  `mac-notification-sys` to Apple's old API, deprecated since macOS 11. Open reports on macOS 26: no banner in
  release builds, no banner while the app is in front, a send that gets stuck. 5 or 6 packages on each system.
- **A rename that can never replace a file** exists on both systems (`renamex_np` with `RENAME_EXCL` on macOS,
  `MoveFileExW` with no flags on Windows). No new library, but a few lines of `unsafe` Rust.
- **Where a file was downloaded from** can be read on both systems with no new library. Chrome and Firefox both
  record it, except in private windows.
- **The text of a PDF on Windows:** Windows has no call for it, so it needs a PDF library of about 23 to 30
  parts. The way Sift reads a scan on macOS may do there too, with no library: Windows can draw a PDF's page
  (`Windows.Data.Pdf`) and recognise text in a picture (`Windows.Media.Ocr`). From memory, not looked up.
- **LM Studio's server,** from its docs on 30 Nov 2026: a model is loaded at the first question that names it,
  and unloaded after 60 minutes with no question, or after the `ttl` a request gives, in seconds. Its list of
  models has every downloaded model, loaded or not.
