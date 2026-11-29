# Prototype notes

The riskiest part of Shelf, tried with Tauri 2: a tray icon and a floating shelf panel that files can be dragged into
and out of. Built and measured on 25 Nov 2026, on a MacBook Pro M5 Pro with macOS 27.2.

> **Verdict: Tauri 2 passes on macOS.** It is small and light, and both risky parts work through plugins. Claude
> checked what a script can drive, then Jerry tried it [by hand](#tried-by-hand-by-jerry-25-nov-2026): dragging in
> and out feels natural, clicking the panel leaves the app in use alone, and the panel does not look out of place.
> **Windows:** it builds into an `.exe` and an installer on GitHub, but nobody has run it there yet. That is the
> next thing to check.

## What is in the prototype

- **Tray icon** (menu bar icon on macOS) with a menu: Show Shelf or Hide Shelf, and Quit Shelf.
- **No Dock icon** on macOS.
- **Shelf panel:** 300 by 380 (320 by 460 since 28 Nov 2026), floats above other windows, opens under the tray icon, can be moved by its header.
- **Drag in:** files and folders dropped on the panel are listed with name and size.
- **Remove:** the X on a row takes it off the shelf. The file on disk is never touched.
- **Drag out:** a row can be dragged to Finder or another app.
- **Low idle cost:** hiding the panel destroys its window and web view. Showing it makes a new one.

Not in the prototype, on purpose: AI, Sift, Expedite, settings, the module system. Settings and the module system
came right after, then Sift: see [Step 1](#step-1-the-core-pieces-26-nov-2026),
[Step 2, part A](#step-2-part-a-the-sift-tab-and-filing-by-click-27-nov-2026) and
[the design round](#step-2-the-design-round-28-nov-2026) at the end.

## How to run it

```bash
pnpm install
```

```bash
pnpm tauri dev
```

The first run compiles about 230 Rust crates: 25 seconds on this Mac, with every core busy. After that, a change to
Shelf's own code rebuilds in 2 to 4 seconds. A packaged app:

```bash
pnpm tauri build --bundles app
```

That takes about 50 seconds and writes `src-tauri/target/release/bundle/macos/Shelf.app`. The build folder
(`src-tauri/target`) has grown to 5.5 GB; `cargo clean` in `src-tauri` empties it.

## Layout

As it is after [the design round](#step-2-the-design-round-28-nov-2026).

| Path                             | What it holds                                                              |
|----------------------------------|----------------------------------------------------------------------------|
| `src/`                           | The interface: React, TypeScript, SCSS, built by Vite                      |
| `src/panel/`                     | The panel's frame: the header, the tabs, which module's view shows, the themes (`themes.scss`, `theme.ts`) and the Shimmer |
| `src/shelf/`                     | The shelf's view, its calls to the core, drag out                          |
| `src/sift/`                      | Sift's view (`SiftView.tsx`), its cards and lines (`FileCard.tsx`), the donut, the preview, and its calls to the core |
| `src-tauri/src/modules/mod.rs`   | The list of modules, and which of them run. Plain Rust, with unit tests    |
| `src-tauri/src/modules/shelf/`   | The Shelf module. `items.rs` is the shelf itself: plain Rust, no Tauri, no window code, with unit tests. `commands.rs` is what the interface may ask of it |
| `src-tauri/src/modules/sift/`    | The Sift module. Everything but `mod.rs` and `commands.rs` is plain Rust with unit tests. `listing.rs` is the one to read first: what the view shows and what its buttons do |
| `src-tauri/src/settings.rs`      | The settings file, and each module's own values in it. Plain Rust, with unit tests |
| `src-tauri/src/log.rs`           | The action log: move, rename, undo. Plain Rust, with unit tests            |
| `src-tauri/src/reveal.rs`        | Shows a file in Finder or Explorer. One part per system                    |
| `src-tauri/src/preview.rs`       | A file's picture as Finder shows it. macOS only for now                    |
| `src-tauri/src/theme.rs`         | The panel's theme, as the settings file names it                           |
| `src-tauri/src/lib.rs`           | The glue: reads the settings, starts the modules that run, builds the tray |
| `src-tauri/src/commands.rs`      | What the interface may ask the core itself to do                           |
| `src-tauri/src/panel.rs`         | The panel's window: create, place, destroy. One part per system            |
| `src-tauri/src/tray.rs`          | The tray icon and its menu                                                 |
| `src-tauri/src/dev.rs`           | A test aid, only built with `--features dev-control` (see below)           |
| `src-tauri/src/scratch.rs`       | For tests only: a scratch folder per test                                  |

The shelf's list lives in the Rust core, not in the page. That is what lets the web view be destroyed while the shelf
keeps its files, and it keeps core logic free of interface code. About 5000 lines in all, tests included.
The prototype alone was about 1000.

## Measurements

Release build, on this Mac. Memory is the "Memory" column of Activity Monitor (physical footprint), added up over
Shelf and the WebKit helper processes that work for it.

| State                                  | Memory    | Processes                                           |
|----------------------------------------|-----------|-----------------------------------------------------|
| Started, panel never opened            | **15 MB** | Shelf alone                                         |
| Panel open, 3 files listed             | **63 MB** | Shelf 25, web content 20, GPU 13, networking 5      |
| Panel hidden again                     | **39 MB** | Shelf 24, GPU 10, networking 5                      |

- **Processor when idle:** 0 % in all three states.
- **Reopening the panel:** about 65 ms from Show to the list being painted (64, 72 and 63 ms over three tries). So
  destroying the web view on hide costs nothing you can see.
- **App size:** `Shelf.app` is **3.3 MB**, and 1.6 MB zipped. Apple Silicon only; a build for Intel Macs too would be
  about twice that.
- **Interface bundle:** 247 KB of JavaScript (76 KB gzipped), most of it React.
- **Windows installer:** 1.2 MB (built on GitHub, not yet run).

One thing differs from the plan. The README said that with no window open only the Rust process runs. That is true
until the panel is first opened. After that, two WebKit helpers (GPU and networking, 15 MB together) stay until Shelf
quits. They were still there more than a minute after hiding. Destroying the web view still saves 24 MB each time.

## What works

Checked by Claude on this Mac, by driving the app from a script (see [how](#how-it-was-tested-without-a-mouse)).

| What                                                                                   | Result |
|----------------------------------------------------------------------------------------|--------|
| `pnpm tauri dev` builds and starts the app                                             | Yes    |
| The tray icon is in the menu bar                                                       | Yes: the system reports it visible, with a place just right of the notch |
| No Dock icon                                                                           | Yes, in dev and in the packaged app |
| Quit                                                                                   | Yes: gone in under 200 ms, helpers too |
| The panel opens under the tray icon, 6 points below the menu bar                       | Yes, after a workaround (below) |
| Showing the panel does not bring Shelf to the front                                    | Yes: Firefox stayed the front app through every show and hide |
| The panel is a real non-activating macOS panel                                         | Yes: `NSPanel`, non-activating style, floating level, not the key window |
| The page renders in the system web view, in dev and packaged (with a content security policy) | Yes |
| Files held over the panel light it up; leaving clears it                               | Yes, with simulated events, and by hand from Finder |
| Dropped files are listed with name and size                                            | Yes, with simulated events, and by hand from Finder. A French name with an accent, a folder and a missing file all behave |
| Dropping the same files twice                                                          | No duplicates |
| Remove takes the row away and leaves the file on disk                                  | Yes, the file was read back intact |
| Hide destroys the window and its web content process                                   | Yes |
| The list is still there when the panel is shown again                                  | Yes |
| Windows or processes piling up over many show and hide rounds                          | None |
| Dragging a row out to Finder and to another app                                        | Yes, by hand: it starts at once and feels natural |
| The menu says Show Shelf or Hide Shelf to match the panel                              | Yes, after a fix (below) |
| Rust unit tests, linter (`cargo clippy`), formatter, TypeScript check                  | 4 of 4 pass, no warnings |

"Simulated events" means the drop was injected where Tauri hands it to the page. The step before that, macOS giving
the drop to Tauri, is covered by the drags done by hand.

## What felt off or needed a workaround

1. **Placing the panel under the tray icon.** Tauri's `monitor_from_point` compares in points on macOS while the
   tray icon's position comes in pixels. On a Retina screen it found no screen, and the panel opened in the middle.
   Fixed in `panel.rs` by looking through the screens ourselves. A Tauri quirk worth reporting upstream.
2. **WebKit helpers stay after the web view is destroyed** (see Measurements). Nothing in Tauri's API ends them.
3. **Drag out offers copy or move, not both.** Finder offers both and lets the place you drop on choose. The plugin
   makes you pick one per drag. The prototype uses copy: the file stays where it was and the destination gets a copy.
   With move, apps that only accept copies (a browser's upload box, a chat app) would refuse the drop.
4. **The picture under the pointer while dragging must be a PNG you supply.** The prototype draws a plain sheet of
   paper. The file's real icon would need a little native code in the core.
5. **A drag that starts with no mouse button held gets stuck.** Seen by accident: a test script sent fake pointer
   events to a row, the plugin started a real drag, and with no button down macOS kept it waiting. Shelf then did
   not quit normally and had to be killed. A person cannot do exactly that, but a very quick press, flick and
   release might release the button before the drag begins. Jerry tried fast flicks by hand and nothing got stuck.
   If it ever shows up, the fix is a check in our own drag code (next point).
6. **If 3 or 4 matter,** the `drag` crate under the plugin is about 250 lines for macOS and 400 for Windows.
   Replacing it with our own code is realistic, and would cover 5 as well.
7. An invisible 500 by 500 window belonging to Shelf appears after the first Show and stays. It does not multiply.
   Not looked into.
8. pnpm 12 refuses to install while a package's build script is unreviewed. `pnpm-workspace.yaml` marks
   `@parcel/watcher` (an optional part of Sass, not needed here) as not allowed.
9. **The menu kept saying Hide Shelf after the panel was hidden.** Found by Jerry by hand, missed by the scripted
   checks, which never read the menu's text. Cause: Tauri keeps a destroyed window in its list for a moment, and
   the menu's text was decided from that list right after hiding. Fixed: `panel.rs` now keeps its own record of
   whether the shelf is open. The test aid's `state` command prints the menu's text, and the fix was checked with it.
10. A leftover of the same cause: Hide followed by Show in the very same instant fails to reopen, because the old
    window is not gone yet. The panel stays closed, the menu stays right, and the next Show works. Only a script can
    be that fast. Not fixed.

## Plugins

Versions are the current ones on 25 Nov 2026, read from crates.io and npm, not from memory.

| Piece               | Version | For                                      | How mature it looks                                                                 |
|---------------------|---------|------------------------------------------|-------------------------------------------------------------------------------------|
| `tauri`             | 2.12.7  | Everything                               | Stable, 20 million downloads in 90 days. Tauri 3 is in alpha: stay on 2 for now     |
| `tauri-plugin-drag` | 2.1.1   | Dragging files out                       | By CrabNebula, a company run by Tauri maintainers. Small. Last release May 2026, repository still active. 100 000 downloads in 90 days |
| `tauri-nspanel`     | 2.1.1   | A panel that does not take focus (macOS) | One maintainer. On crates.io since Sept 2026, 60 000 downloads. Used by Cap, Handy, screenpipe, EcoPaste |

Dragging files **in** needs no plugin: Tauri gives the dropped files' paths itself.

### Is `tauri-nspanel` needed?

Yes on macOS. Confirmed by hand: with it, clicking the panel leaves the other app its menu bar and typing cursor.

- A normal Tauri window on macOS is an `NSWindow`. Clicking it activates the app: Shelf would come to the front and
  the app in use would lose its menu bar and its focus.
- Tauri has `focusable(false)`. On macOS it only stops the window from becoming the key window. The click still
  activates the app.
- Only an `NSPanel` with the "non-activating" style avoids that. That is what the plugin gives, and the running
  panel does report that style.
- **On Windows the plugin is not used.** Tauri's `focusable(false)` sets `WS_EX_NOACTIVATE` there, which is the
  Windows way to do the same thing.

What to know about it:

- It works by swapping the window's class to a panel class while the app runs. That is a known trick, not an official
  Tauri feature, and it could break with a Tauri or macOS update.
- It calls one private macOS method (`_setPreventsActivation:`). Fine outside the Mac App Store, a risk inside it.

## How it was tested without a mouse

This session cannot move the mouse or take screenshots on the Mac: macOS did not give it those permissions. So:

- `--features dev-control` adds a few commands read from standard input: `show`, `hide`, `toggle`, `state`, `quit`,
  and `eval <script>`, which runs a script in the panel's page. It is off in a normal build, and the packaged app
  measured for size does not contain it.
- Since Step 1, `state` also says whether the Shelf module runs and what its `shelf_items` command answers. In such
  a build, `SHELF_DATA_DIR` names a scratch folder for the settings and the action log, so that a test never touches
  the real ones.
- Since Step 2, `state` says the same for Sift: whether it runs, and the names `sift_list` answers with.
- **When the screen is asleep the page draws nothing.** Clicks and lists still work, but anything that moves (the
  sheet's slide) stays at its first frame. A script can step it by hand: `document.getAnimations()`, then set
  `currentTime` or call `finish()`, and read where things are.
- The panel's page does not pick up a change to the interface's code while it is open. Hide and show the panel.
- Memory was read with `footprint`, windows with the system's window list, the front app with `lsappinfo`.
- `pnpm tauri dev` does not pass standard input on, so the scripted checks ran on the binary it builds, started
  directly. `pnpm tauri dev` itself was checked to build, start, and show no Dock icon.

What that does **not** cover is what only a hand on the trackpad shows. Jerry did that part.

### Tried by hand by Jerry, 25 Nov 2026

With `pnpm tauri dev`, on the same Mac.

| #  | What                                                                                  | Result |
|----|---------------------------------------------------------------------------------------|--------|
| 1  | The icon is in the menu bar; Show Shelf opens the panel under it                      | Yes    |
| 2  | Clicking the panel leaves the other app its menu bar and typing cursor                | Yes    |
| 3  | A file dragged from Finder gives a blue outline, then is listed                       | Yes    |
| 4  | Dragging a row out to Finder and to another app starts at once and feels natural      | Yes    |
| 5  | Fast press, flick and release: a picture stuck to the pointer?                        | No, it is fine |
| 6  | Rows and X buttons highlight under the pointer                                        | Yes    |
| 7  | The panel can be dragged by its header                                                | Yes    |
| 8  | The X on a row removes it and the file stays                                          | Yes. Clicking the panel's own X is what showed the menu bug (point 9 above, fixed) |
| 9  | Hide, then show: the files are still listed                                           | Yes    |
| 10 | The look: corners, shadow, blurred background, light and dark                         | Yes    |

In Jerry's words: the app looks really clean and extremely natural, it does not feel out of place, and hovers and
colours all work.

Points 2, 4 and 5 were the ones that decided between Tauri and the Swift fallback. All three pass.

## Choices made to get a prototype, all open

- The panel opens under the tray icon every time. Its position is not remembered.
- A click on the tray icon opens the menu. It could toggle the shelf directly.
- Drag out copies. The item stays on the shelf afterwards.
- An item whose file no longer exists is dropped from the shelf the next time the panel opens.
- Folders show "Folder", not a size.
- The shelf is forgotten when Shelf quits.
- The interface is in English only.
- The icons (app, tray, drag picture) are placeholders.
- No ESLint yet. The TypeScript settings are the ones from `jerrydev`.
- The app is not signed with a developer certificate or notarized. Friends would need that to open it without a
  warning, as with the Expedite CLI.

## To test on Windows

None of this has run on Windows. What is known so far:

- **The code compiles for Windows.** Checked from the Mac with `cargo check --target x86_64-pc-windows-msvc`: no
  errors, and no linter warnings. That covers the Windows part of `panel.rs`, written from the documentation, and
  every Tauri and plugin call it makes.
  That check links nothing and skips the step that puts the icon in the `.exe` (this Mac has no Windows resource
  compiler, so a stand-in that writes an empty file took its place, set with `RC_x86_64_pc_windows_msvc`).
- **It builds for real on GitHub.** `.github/workflows/windows.yml` built it on a Windows runner at the first try,
  in under 7 minutes (Rust 1.100, no warnings from Shelf's code). It made `shelf.exe` and an installer,
  `Shelf_0.1.0_x64-setup.exe`, of 1.2 MB. The download with both is 2.8 MB.

**What to try on a Windows machine, and how to get the build onto it:** [windows-checklist.md](windows-checklist.md).
The points most likely to need work: dragging the panel by its header on a window that cannot take focus, where
the panel opens when the tray icon is in the overflow area, and the look (no blur, square corners).

## Recommendation

**Keep Tauri 2. The Swift fallback is not needed on macOS.**

- The lightweight goal is met with room to spare: a 3.3 MB app, 15 MB when idle, 63 MB with the panel open.
- The two risky parts both work, by script and by hand: the panel is a real non-activating panel that leaves the app
  in use alone, and files drag in and out naturally.
- The rough edges left are in the drag plugin (copy or move, the picture under the pointer), and they have a known
  way out: write those 250 lines ourselves. That is far less work than a native Swift app plus a separate Windows
  app.
- **Windows is the remaining unknown.** The code compiles for it, but nobody has run it. It needs its own pass
  on a real machine before building modules on top: the list is above.

## Step 1: the core pieces (26 Nov 2026)

Built after the prototype and before any real module: what every module needs. With the default settings the app
behaves exactly as before.

- **The list of modules.** A module describes itself with an id, a name and the systems it supports. The shelf is
  the first one.
- **Settings.** `settings.json`, in the system's folder for app data (`~/Library/Application Support/net.jerryxf.shelf/`
  on macOS, `%APPDATA%\net.jerryxf.shelf\` on Windows). For now it holds which modules are on.
- **On and off.** A module that is off, or that does not support the system, is never started. For the shelf that
  means no list of files, no Show Shelf entry in the tray menu, and a panel that does not open. To try it, set
  `"shelf": false` in the settings file and restart.
- **The action log with undo.** `actions.jsonl`, in the same folder, with one line of JSON per action. The core moves
  or renames a file and writes the line. Undo moves the file back and writes a line too. Nothing calls it yet: Sift
  will be the first.

### Checks

| What                                                                        | Result |
|-----------------------------------------------------------------------------|--------|
| Rust unit tests                                                             | 29 pass (4 in the prototype). One more, a move between two disks, only runs when a second disk is named |
| Linter with and without the test aid, formatter, TypeScript check           | No warnings |
| Compiles for Windows (`cargo check`, from the Mac)                          | Yes |
| By script, default settings: show, add, list, remove, hide then show, quit  | As before. The first start writes `settings.json` |
| By script, with the shelf off                                               | The app starts and quits. No shelf entry in the menu, the panel stays closed, and the shelf's commands answer "The Shelf module is off." |
| By script, with a settings file that is not valid                           | The app starts with the defaults, says why on standard error, and leaves the file as it is |
| A move between two disks, on a scratch disk image                           | Refused with a clear error. The file stays where it was |
| Anything downloaded                                                         | Nothing. `serde_json` and `time` were already there as parts of Tauri |

Not checked: anything on Windows beyond compiling, and nobody tried the app again by hand. **The Windows download
on GitHub was built before this step and does not contain it.**

### The first try by hand: the keyword field (28 Nov 2026)

Jerry's words: "when adding a keyword, it looks broken, the cursor doenst change, there is no typing blinking
cursor, no dismiss button". Later the same evening: "yes letters appear. wait it's working now for some reason".
So it came and went, and the cause is not proven.

What was measured in the app, with the test build on scratch folders:

| Question                                              | Answer |
|-------------------------------------------------------|--------|
| Are the field's styles right in the app's web view?   | Yes: a text pointer, text that can be selected, a caret in the text's colour |
| Does the field get the focus after "+ keyword"?       | Yes: it is the active element, and typed text goes into it |
| Does the window take the keyboard when it opens?      | Yes in 3 runs of 4, from the test aid and from the panel's gear, with another app in front before. The run that failed was the one where Jerry was at the keyboard at that moment |
| Does the folder picker take the keyboard away?        | No. After Cancel, Shelf is still the app in front and the window has the keyboard |
| What does the field do when Shelf is not in front?    | It opens and has the focus, but the page does not have the keyboard |

The reading, not proven: the window was shown while another app kept the keyboard. The web view then draws no
caret and does not change the pointer, which is what Jerry saw. One click in the window gives it the keyboard,
which fits "it's working now". Apple's developer forum has reports since macOS 14 that an app with no Dock icon is
shown without being made the app in front (threads 739075, 832795 and 836619). Nothing was changed in how the
window asks for the keyboard: there is no failure to fix it against.

If it comes back, look at the three round buttons. Grey means the window does not have the keyboard, and one
click in it should be enough. Coloured means the cause is somewhere else.

What was changed:

- **The field has an X,** at its right end, and looks like a keyword being typed (`Keywords` in
  `src/sift/FolderCard.tsx`, `.folder_word--new` in `src/sift/SiftSettings.scss`).
- **Escape, the X, and Enter on an empty field end it directly.** Before, they made the field lose the focus and
  let that end it. Checked by script with another app in front: each one closes the field, and no word is added.
- **The test aid** has `cancel-picker`, which cancels the folder picker, and `state` says whether Shelf is the
  app in front (`app active`) on the settings window's line.
- **The three states the mock-up did not draw** stay as built. There is now a picture of the third, the line
  under the list.

Still to try by hand: the X and the field with a real pointer and keyboard, and the name field of a card.

### Choices made to get it built, all open

- Modules live in `src-tauri/src/modules/<id>/`. Settings and the log are single files next to `panel.rs`.
- `shelf.rs` became `items.rs`: a file with the same name as its folder trips a linter rule.
- A module the settings file does not mention is on. There is no "off by default" yet. Worth a second look when Sift
  arrives.
- The first start writes `settings.json` with every module listed, so that there is a file to edit. After that the
  app only reads it.
- The settings are read once, at start. A change by hand needs a restart.
- A settings file that cannot be read gives the defaults for this run and a line on standard error. The file is
  left untouched.
- Each line of the log has `id`, `at`, `module`, `from`, `to`, `reason`, and `undoes` for an undo. Times are in
  universal time (UTC), to the second.
- An undo is a line of its own. An action can be undone once, and an undo cannot be undone, so there is no redo.
- A line of the log that cannot be read is skipped, never removed. The log only ever adds lines.
- A move does not create the folder it moves into. Folders can be moved as well as files.
- A path that is not valid Unicode is refused, because it could not be written in the log.
- On a system that is neither macOS nor Windows, no module runs.

### Open points

- **Moves between disks are refused.** On this Mac, Downloads and both OneDrive folders are on the same disk, so
  Sift's main route works. A friend with OneDrive on a second drive would hit the refusal.
- **A very small gap in "never overwrite".** The log checks that the destination is free, then renames. A file
  created there by another program in between would be replaced. Closing the gap needs one system call per system.
- **A rename that only changes letter case** (`Notes.pdf` to `notes.pdf`) is refused on a disk that ignores case,
  which is the default on both systems.
- **If the log line cannot be written after the move,** the file is moved back. If that fails too, the file stays
  moved and unlogged.
- **An unreadable settings file is only reported on standard error.** A friend with the packaged app never sees
  that. It needs the interface: a notification or the settings window.
- **Two copies of Shelf running at once** could give two actions the same id. Nothing stops a second copy today.
- **When Sift gets its view in the panel,** two places need a second look: the check in `panel.rs` before the panel
  opens, and the shelf's entry in the tray menu. Both assume the panel only shows the shelf. **Done in Step 2,
  part A.**

## Step 2 so far: Sift's logic (26 Nov 2026)

Only the logic, in `src-tauri/src/modules/sift/`, in plain Rust. On that day the app did not use it: nothing watched a
folder, and there were no settings, no commands and no view. [Part A](#step-2-part-a-the-sift-tab-and-filing-by-click-27-nov-2026)
put it to use the day after.

- **Course folders.** The current session is the `Session N` folder with the highest number. Its folders are the
  courses, in alphabetical order whatever their case and accents.
- **Order.** For a file, the folders named in the file's name come first. Nothing is guessed.
- **Waiting files.** The files in a folder that wait to be filed, newest first.
- **Filing.** One file goes into a course folder through the action log, so that it can be undone.

### Checks

| What                                                                    | Result |
|-------------------------------------------------------------------------|--------|
| Rust unit tests                                                         | 49 pass: 29 from before, 20 for Sift. Two more only run when asked for |
| Linter with and without the test aid, formatter, TypeScript check       | No warnings |
| Compiles for Windows (from the Mac)                                     | Yes |
| The course folder finder on a real school folder, reading names only    | It finds the latest session and its folders |

Not checked: none of this has run inside the app, and nothing on Windows beyond compiling.

### Choices made to get it built, all open

- The current session is the one with the highest number.
- A folder's name must be in the file's name as whole words: `TOK` is found in `ToK-essay.docx`, not in `tokyo.pdf`.
  A name of several words must be there in full and in order. Case and accents do not count.
- Left out of the waiting files: folders, hidden files, the system's own files, empty files, and downloads in
  progress (names that end in `.crdownload`, `.part`, `.partial`, `.download` or `.opdownload`). Firefox keeps an
  empty file under the final name while it downloads, which is why empty files are left out.
- A file "arrived" when it was made. A file moved into Downloads from somewhere else keeps its older time.
- If a file of the same name is already in the course folder, filing is refused. Nothing is renamed to make room.
- The reason written in the action log is "You chose" and the folder's name.

### Read up for the rest of step 2, not tried

From a web search on 26 Nov 2026. None of it has been tried in Shelf, and the library counts are estimates.

- **Watching a folder:** the `notify` library (9.0.0) adds about 4 small libraries on macOS and 3 on Windows, and
  uses each system's own watcher.
- **macOS protects Downloads.** The first time Shelf looks there, macOS asks the user. `Info.plist` needs a line
  that says why (`NSDownloadsFolderUsageDescription`).
- **Notifications:** the official Tauri plugin carries buttons on desktop since 2.6.0 (Oct 2026). On macOS it uses
  an old Apple API, and nothing confirms that it works on macOS 26 or 27.
- **A rename that can never replace a file** exists on both systems (`renamex_np` with `RENAME_EXCL` on macOS,
  `MoveFileExW` with no flags on Windows). It needs no new library, but a few lines of `unsafe` Rust. Rust's own
  safe version is not in the stable release yet. This would close the gap listed under Step 1.
- **Where a file was downloaded from** can be read on both systems with no new library. Chrome and Firefox both
  record it, except in private windows.
- **The text of a PDF:** built into macOS (PDFKit, 1 small library). Windows has no built-in way, so it needs a PDF
  library of about 23 to 30 parts.

## Step 2, part A: the Sift tab and filing by click (27 Nov 2026)

> The view described here was redesigned the day after: see
> [the design round](#step-2-the-design-round-28-nov-2026). What this section says about the look, about Skip and
> about `sift-skipped.json` is how it was on 27 Nov. The rest still holds.

Sift without a model, first half. Sift is a real module now, with a tab in the panel. Nothing watches the folder yet:
Sift looks at it each time the panel opens, each time its tab is shown or left, and after each click.

- **Sift is in the list of modules.** With Sift off nothing of it exists, and the panel is the shelf alone, as before.
- **Its settings** are under `"sift"` in `settings.json`: `school_folder`, `watched_folder` (empty means Downloads)
  and `since`, the moment Sift was first switched on. The README shows the file.
- **New and older.** A file that arrived after `since` is new. One that was there before is an older download.
- **The view,** as in the mock-up: two tabs with the number of new files next to Sift, one row per file, a sure file
  open with its named folder first and marked, an unsure file folded, one line with Undo after a click, the older
  downloads in a strip under a fade, and a bar that slides them up as a sheet, with Skip all.
- **Commands,** all thin: list, file, undo, skip, skip all the older ones, show in Finder. The logic is in
  `listing.rs`, in plain Rust.
- **When a move cannot be done** the row says why in one line and nothing moves.
- **Modules on and off.** The interface asks the core which modules run. With one module the header has its name
  and no tabs. The panel opens when either module runs, and the tray entry is named after what it shows.
- **macOS and protected folders.** `Info.plist` now says why Shelf looks in Downloads, and in a folder kept in the
  cloud (the school folder may be in OneDrive).

### How a module keeps its own values

`settings.json` has `"modules"`, and next to it one key per module, named by the module's id. The core reads and
writes what is under that key as a piece of JSON it does not look into. The module describes its values in a type
of its own (`Config` in `sift/config.rs`) and asks the core to read them as that type.

- A new value for a module is one line in that module. Nothing changes in the core.
- A key the app does not know is kept as it is, as for an unknown module in `"modules"`.
- A slip in a module's part (a wrong key, a number where a text belongs) is that module's to report. Sift says it in
  its tab.

The other way considered: one object per module with `"on"` inside it. That would have changed the file that step 1
already writes.

### Checks

| What                                                                         | Result |
|------------------------------------------------------------------------------|--------|
| Rust unit tests                                                              | 80 pass: 49 from before, less one that moved, plus 32 new. Two more only run when asked for |
| Linter with and without the test aid, formatter, TypeScript check            | No warnings |
| Compiles for Windows, and the linter for Windows (from the Mac)              | Yes, no warnings |
| The interface builds for a packaged app                                      | Yes: 255 KB of JavaScript (78 KB gzipped), 247 before |
| Anything downloaded                                                          | Nothing. `time` gained its `parsing` part, which was already there for Tauri |

By script, with the test build, a scratch data folder, and scratch folders standing in for Downloads and for the
school folder:

| Run                                             | Result |
|-------------------------------------------------|--------|
| No settings file, no school folder              | The app starts as before. `settings.json` is written with both modules on and Sift's three values. The panel has two tabs. The Sift tab says "The school folder is not set.", how to set it, and has the button. Downloads is not read |
| The tabs                                        | A click changes the view. The number of new files is next to Sift. The panel opens again on the tab used last |
| The list                                        | New files and older ones are told apart. A folder, an empty file and a download in progress are left out |
| Sure and unsure rows                            | The file with a folder in its name is open, that folder first and marked. The other is folded. The arrow folds and unfolds both |
| Filing                                          | The file is in the course folder, the row is one line with the folder and Undo, the number on the tab goes down, and the action log has the line |
| Undo                                            | The file is back, the row is as before, and the log has a second line |
| A file of the same name is already in the folder | The row says "Chimie already has a file with this name. Nothing was moved." Both files are untouched |
| The folder was removed before the click         | The row says the folder is no longer in the session. Its button is gone at the next look |
| The folder is on another disk                   | The row says so. Nothing moved, nothing in the log. Tried with a small scratch disk image |
| Undo after the file was moved on by hand        | The line says the file is no longer where Sift put it |
| Skip                                            | The row goes, the file stays in Downloads, and `sift-skipped.json` has it |
| The sheet                                       | The bar brings it up and the arrow takes it down. Stepped by hand, because the screen was asleep: halfway, the sheet's top is exactly at the bottom edge of what it covers, and the rows under it have not moved |
| Filing and Undo in the sheet                    | As in the list of new files. The count on the bar follows |
| Skip all                                        | The older downloads are gone, the sheet goes down, the strip goes, and the new files stay |
| Hide then show, and quit then start             | Skipped files stay away. A filed line is gone, as intended |
| Files dropped while the Sift tab shows          | The panel lights up, the files go on the shelf, and the Shelf tab comes to the front. With simulated events, as in the prototype |
| The shelf off, Sift on                          | The panel shows only Sift, with "Sift" and its number in the header and no tabs. The tray menu says Show Sift, then Hide Sift. A dragged file does not light the panel. The settings file is untouched |
| Sift off, the shelf on                          | As before step 2: "Shelf" in the header, no tabs. Sift's commands answer "The Sift module is off." Nothing is written |
| Both off                                        | No entry in the menu, and the panel stays closed |
| A missing comma in `settings.json`              | The app starts with the defaults. The Sift tab says where the slip is (line and column). The file is untouched |
| A wrong key in Sift's part                      | The Sift tab names the wrong key and the three right ones. The file is untouched |
| A school folder that is not there, written with `~` | The Sift tab says so, with the full path |
| Show in Finder                                  | The command runs with no error. A file that is gone gives "This file is no longer there." |

**Not checked:**

- **Anything by hand.** The look, the fade, the slide in real time, hover, a real download: see the list below.
- **The two questions macOS asks,** about Downloads and about a folder kept in the cloud. The scratch folders are
  not protected, so they never came up.
- **Whether Finder really shows the file.** A session cannot see the screen. The command returned with no error.
- **Anything on Windows** beyond compiling. Show in Explorer is written from the documentation.
- **The real folders.** No session looked in the real Downloads.

### To try by hand

With `pnpm tauri dev`. The first three need no setup.

1. **The tabs.** Shelf and Sift in the header. Does the other tab stay still when one is chosen? Is the chosen one
   clear enough, in light and in dark?
2. **The Sift tab with nothing set.** The message, and the button that shows `settings.json` in Finder.
3. **Drop a file while the Sift tab shows.** It should go on the shelf, and the Shelf tab should come forward.
4. **Set the school folder** in `settings.json` (`"school_folder"`, under `"sift"`), then restart. macOS may ask
   about Downloads, and about OneDrive. If the tab says Shelf is not allowed, the line under it says where to allow
   it.
5. **A real download.** Download a file, then open the panel: it should be on the Sift tab as new, and the number
   on the tab should count it. One with a course's name in its name should start open.
6. **A row.** The arrow and the name both fold and unfold. Hover on the folder buttons, Skip and Show in Finder.
7. **File one,** then Undo. Then file one where a file of the same name is already in the folder.
8. **The older downloads.** The fade at the bottom: are the faded rows the right amount? The bar. The slide up and
   down: speed, and whether the sheet reads as coming over the list.
9. **Skip all.** It cannot be undone from the interface. Deleting `sift-skipped.json` brings the files back.
10. **Sift alone.** Set `"shelf": false`, restart: the menu should say Show Sift and the panel should have no tabs.

### Choices made to get it built, all open

- **A module the settings file does not mention is on,** as in step 1. New: Shelf adds the missing line at the next
  start, so the file always shows what there is to switch off. Proposed in the README's open decisions.
- **The current session is the one with the highest number,** as in Sift's logic. Proposed there too.
- **`since` is taken the first time Sift starts,** school folder set or not. So on the first day every file already
  in Downloads is an older download.
- **Skipped files are in `sift-skipped.json`,** not in the settings: Shelf writes that list at every skip, and the
  settings file is for people. A file is known by its name and the moment it arrived, so a later download of the
  same name shows. Entries for files that left Downloads are dropped.
- **Skip has no undo** in the interface.
- **A filed row keeps its line until the panel is closed.** Later, the action log could feed a list of recent moves.
- **The page names a file and a folder, never a path.** The core only files a file that is in the watched folder
  into a folder that is in the current session.
- **Empty texts, not `null`,** for the folders in the settings: the file then has quotes to type between.
- **A path may start with `~`.**
- **An unknown key in Sift's part is an error,** so that a slip in a key's name is said and not ignored.
- **A button shows `settings.json` in Finder** when Sift cannot start for a reason in that file. Until the settings
  window, this is how someone finds the file.
- **The sheet does not paint a background.** The list in front shrinks from the bottom as the sheet rises, so it
  looks covered, and the window's own see-through material stays the same everywhere. A sheet painted in a plain
  colour would not match the material around it.
- **The fade is a mask on the rows,** for the same reason: there is no one colour to fade to.
- **The shelf's count is next to its tab too,** as it was next to its title.
- **The tray entry says Show Sift** when Sift runs without the shelf, and Show Shelf otherwise.
- **The panel opens on the tab used last.** It is remembered by the page, so a new installation starts on the first.
- **Files dropped on the panel go on the shelf whichever tab shows.**
- **The sizes and colours of the mock-up,** with two new colours in `index.scss`: green for done, orange for the
  line that says what went wrong.
- **Sift's commands run away from the main thread.** A look in a folder can wait on macOS's question or on a slow
  cloud folder, and the tray must stay alive meanwhile.
- **Show in Finder uses the system's own command** (`open -R`, `explorer /select,`), with no library.

### Open points

- **"Arrived" is still when the file was made.** A file moved into Downloads from elsewhere, or one whose date the
  browser set to an older one, counts as an older download even on the day it arrives. It is not lost: it is in the
  strip at the bottom. macOS keeps a real "date added" for each file, which would fix it there. Not tried.
- **The line for a folder kept in the cloud** (`NSFileProviderDomainUsageDescription`) is there from reading, not
  from a test. One report says that without it macOS refuses without asking.
- **In `pnpm tauri dev` the questions from macOS may name the terminal,** not Shelf, or not come at all if the
  terminal is already allowed. The packaged app is where to check them.
- **A Windows path in `settings.json` needs two backslashes for one** (`"C:\\Users\\..."`), or forward slashes.
  That is JSON's rule, and a trap until the settings window.
- **Hundreds of older downloads** are all sent to the page and all drawn in the sheet. Fine for a few hundred. Not
  measured beyond the scratch folders.
- **A change in Downloads while the panel is open** shows only after a click or a change of tab. The watcher is
  part B.
- **The unreadable settings file is now said in the Sift tab,** but only there. With Sift off it is still only on
  standard error.
- **An Undo button the row can no longer honour** (the file was moved on by hand) stays, with its line, until the
  panel closes.

### Part B, still to do

The watcher and the notification, as in [the notes above](#read-up-for-the-rest-of-step-2-not-tried). Each needs a
library that is not in the project yet, so each is Jerry's call first.

## Step 2, the design round (28 Nov 2026)

Jerry tried part A by hand on 27 Nov ("it works"), and came back with six points on the interface. The view was
redesigned over six clickable mock-ups, then built. The README's Sift section has every decision. This section says
what was built, how it was checked, and what is still open.

### What was built

- **The panel is 320 by 460** (it was 300 by 380).
- **Cards.** One per file: Finder's picture, the name, a line with kind, size and when it arrived, Skip or Hide,
  Show in Finder, and the folder buttons under it. A folded card is 73 points tall.
- **The folder row.** The first row of buttons shows. The page counts on the laid-out row how many buttons wrapped
  under it, and the button at the end says so ("+2") and unfolds them.
- **Course colours.** Eight colours, given by a folder's place in the session's alphabetical list.
- **Previews.** A new command asks macOS for the file's picture (Quick Look) and gives the page a PNG. The page asks
  as a row comes into view, once per file.
- **Skip and Hide.** `sift-aside.json` replaces `sift-skipped.json`. A skipped file is an older download for the
  core at once. The page keeps its "Skipped" line among the new files until the panel closes.
- **Hidden files** are listed at the end of the sheet, under a divider. One whose time has run out (`hide_days`,
  30 by default) is shown again at the next look.
- **Hide all, with Undo.** The core answers with the names it hid, and Undo shows those again.
- **The summary of the older downloads:** a donut drawn by the page, and the counts next to it.
- **Show in Finder on a filed line** shows the file where the action log says it went.
- **Themes.** Six still meshes in `themes.scss`. The core only carries the two names from `settings.json` to the
  page. The page keeps the last theme it read, so the panel opens in it at once.
- **Waiting.** The Shimmer says "Looking for new files" when the first look takes more than 0.3 s. A folder button
  shows a spinner when its move takes more than 0.25 s.
- **Looser matching of names** in `order.rs`: whole, a short form, letters in order. Three strengths, not a number.

### Checks

| What                                                                 | Result |
|----------------------------------------------------------------------|--------|
| Rust unit tests                                                      | 87 pass: 80 from before, less the ones for the skip list, plus the new ones. Two more only run when asked for |
| Linter with and without the test aid, formatter, TypeScript check    | No warnings |
| The linter for Windows (from the Mac)                                | No warnings |
| The interface builds for a packaged app                              | Yes: 263 KB of JavaScript (81 KB gzipped), 255 before. 12 KB of styles |
| Anything downloaded                                                  | One library, with Jerry's yes: `objc2-quick-look-thumbnailing` 0.3.2 (9 KB). It only describes macOS's preview functions to Rust. Everything it needs was already here for Tauri |

By script, with the test build, a scratch data folder, and scratch folders standing in for Downloads and for the
school folder (five course folders, four new files, three older ones):

| Run                                    | Result |
|----------------------------------------|--------|
| The list                               | Four cards, newest first, each with its line of kind, size and time. The two files that name a course have that folder first and tinted. Every card says "+2" |
| Previews                               | The four cards in view have their picture. The cards in the sheet get theirs when the sheet comes up |
| The panel's size and the theme         | 320 by 460. With `"dark": "dusk"` in the settings and the Mac in dark mode, the page is on Dusk, dark |
| Filing and Undo                        | The file is in the course folder and the card is one line with the folder, Undo and Show in Finder. Undo brings the card back |
| Skip, and its Undo                     | The card becomes a "Skipped" line with Undo and Hide, and the number on the tab goes down. Undo brings the card and the number back |
| Skip, then Hide on the line            | The line goes. The file is under "Hidden · 1" in the sheet, and the summary counts "1 hidden" |
| Hide on an older card                  | It goes under the divider at once |
| Hide all, and its Undo                 | Every older card is hidden and the button says Undo. Undo brings back the ones Hide all hid, and leaves hidden the two that were hidden before |
| Show on a hidden line                  | The file is an older card again, also when it was new before it was skipped |
| Unfolding the folders                  | The card goes from 73 to 99 points, with every folder showing |
| Closing and opening the panel          | A file skipped just before is a normal card among the older downloads |
| `sift-aside.json`                      | A skipped file has its name and arrival. A hidden one also has the moment it was hidden. Skips that change nothing are dropped |

**Not checked:**

- **Anything by hand.** The look of every theme in the real panel, the previews on real files, hover, the slide of
  the sheet. See the list below.
- **Light mode in the app.** The Mac was in dark mode during the run. The mock-ups were looked at in both.
- **The two Show in Finder buttons.** Not clicked, so as not to leave Finder windows open. The path a filed line
  shows is unit tested.
- **A file hidden for 30 days coming back.** Unit tested with a made-up clock, not waited for.
- **The Shimmer and the spinner in the app.** Nothing was slow enough on scratch folders to show them.
- **Windows,** beyond the linter. There a file has a plain drawn icon, and the panel's corners are square.

### To try by hand

With `pnpm tauri dev`. The school folder must be set, as before.

1. **The size.** 320 by 460. Is it right for both tabs?
2. **A card.** The preview of a PDF, of a picture, of a Word file. The line under the name. Is 28 points enough for
   the preview?
3. **The folder row.** The first row, the "+2" button, unfolding and folding. Hover on a folder button.
4. **A file that names a course.** Its folder is first, tinted and ringed in its colour. Try a short form, such as
   a file called `phys_notes.pdf` with a `Physique` folder.
5. **File one.** The line, Undo, and the magnifying glass next to Undo: it should show the file in its course folder.
6. **Skip one.** The line with Undo and Hide. A double click on Skip should land on Undo. Close and open the
   panel: the file should be a card in the older downloads.
7. **The summary at the bottom.** The donut, the counts, the room above and under it.
8. **The sheet.** Hide on a card. The "Hidden" divider and its lines. Show. Hide all, then Undo.
9. **Themes.** In `settings.json`, set `"theme": { "light": "dawn", "dark": "dusk" }`, then close and open the
   panel. Try `blush`, `glacier`, `latte` and `burgundy`. Switch the Mac between light and dark with the panel open.
10. **The Shelf tab** on a theme. It was not redesigned: does it still look right next to Sift?

### Tried by hand by Jerry, 28 Nov 2026

With three made-up files put in Downloads for it: a PDF named with a short form of a course, a Word file that names
a course whole, and a picture that names none.

| What                                              | Result |
|---------------------------------------------------|--------|
| The size, on both tabs                            | Good |
| The folder row, "+N", a file that names a course  | Good |
| Filing, Undo, Show in Finder on the filed line    | Works |
| The sheet: Hide, Show, Hide all and its Undo      | Works |
| Themes                                            | They work |
| The preview on a card                             | Asked for a bit bigger, without moving the rest |
| A double click on Skip                            | **It landed on Hide,** not on Undo |
| The Shelf tab on a theme                          | Not answered |

Two changes came from it, both built the same day:

- **The preview is 34 points** (it was 28). The card is as tall as before, and the name starts at the same place:
  the room on each side of the picture gave the 6 points. Measured in the app: the picture is 34 by 34, and the text
  starts 50 points from the panel's edge, as before.
- **On a skipped line, Hide comes first and Undo is last,** at the right end. Measured in the app: the Skip button
  is 22 points wide and Undo, 46 wide, covers all of it. The lowest 6 points of Skip's place are under the line,
  where a click does nothing. No part of it is over Hide.

The check for those two: the same scripted run on scratch folders, the 87 unit tests, the linter with and without
the test aid, the formatter, the TypeScript check and the Windows linter. Nothing was downloaded.

The six mock-ups were copied into the repo the same day, at Jerry's request:
[docs/sift/design-rounds](sift/design-rounds), listed in [docs/sift/README.md](sift/README.md).

### Choices made to get it built, all open

- **The theme is under `"theme"` in `settings.json`,** not under a module: it is the panel's. It is read each time
  the panel opens, so a change by hand needs no restart.
- **A theme name Shelf does not know counts as `system`.** A dark theme named for light mode is used as it is, with
  light text.
- **`hide_days` is a number of days,** and 0 means for good. The settings window can offer 14, 30, 90 and "never".
- **A hidden file comes back as an older download,** never as a new file, also when it was new before.
- **Undo of Hide all** brings back what Hide all hid, not what was hidden before it.
- **The summary counts a file under the first folder it names.** A file that names two courses counts once.
- **"Other" and "hidden" are greys.** In dark mode "hidden" is the brighter one: a darker grey would not show.
- **The kind on a card is the end of the file's name,** in capitals (`PDF`). Finder's own words for a kind would
  need one more call to the system.
- **Previews are asked for at 34 points** (28 until Jerry tried it), at the screen's own sharpness, and kept until
  the panel closes.
- **A missing preview is a plain drawn icon,** the same for every kind.
- **The accent blue is darker in light mode** (`#0071e3`), so that white text on it can be read.
- **The Shelf tab kept its rows.** It uses the same colours, so it follows the theme.
- **The Shimmer does not keep step with the clock** as the site's does: Shelf shows one at a time.
- **Files skipped with the build of 27 Nov come back.** `sift-skipped.json` is not read any more.

### Open points

- **How Sift is told where to file** was rethought the same day: see the next section.
- **The settings window is next,** and with it: the folder picker (one more library, not yet agreed), the themes
  as a picker, `hide_days`, and a button to clear each of Shelf's own files.
- **A hand edit of `settings.json` made before 28 Nov has no `hide_days` line.** It counts as 30.
- **The Trash button** has its place on the card, next to Show in Finder. Not decided, not built.
- **Hundreds of older downloads** are all drawn in the sheet, as before. Their previews are only asked for as they
  come into view.
- **A change in Downloads while the panel is open** still shows only after a click or a change of tab. The watcher
  comes after the settings window.
- **The stand-in for the Windows resource compiler** that the check from the Mac needs must now say it is GNU
  windres when asked with `-V`, and write an empty file at the path after `--output`.

## Step 2, the list of folders (28 Nov 2026)

Jerry's idea, after trying the view: Sift should not be only for school. It no longer looks for a `Session N`
folder in a school folder. It files into a list of folders from the settings. The README has the decisions, under
"Where Sift files". This section says what was built and how it was checked.

### What was built

- **`"folders"` under `"sift"` in `settings.json`** replaces `"school_folder"`. A line has a `path`, and if wanted
  `inside`, `name` and `keywords`. A line with an empty path is passed over.
- **`folders.rs` was written again.** It reads the list from the disk at each look: the folders inside a folder, in
  alphabetical order, and the folders named alone. A folder given twice is offered once, at its first place, with
  the name and keywords of the line that names it alone.
- **Keywords in `order.rs`.** One found whole in the file's name names the folder. The three ways a folder's own
  name is found did not change.
- **A choice carries the folder's path and its place in the list.** The page gives the path back on a click, and
  takes the colour from the place. The listing no longer has a session name or a list of courses.
- **The core checks the path of a click against the list** as it is at that moment. A folder that is not on it is
  refused, whatever the page says.
- **In the page,** the colours are `--folder-0` to `--folder-7` (they were `--course-`). A folder button's tooltip
  is the folder's full path.
- **The sentences macOS shows** when it asks about Downloads and about a folder kept in the cloud say "your
  folders", not "your course folders".

### Checks

| What                                                              | Result |
|-------------------------------------------------------------------|--------|
| Rust unit tests                                                   | 87 pass. The five about `Session N` went. Five came: three for the list, two for keywords and places |
| Linter with and without the test aid, formatter, TypeScript check | No warnings |
| The linter for Windows (from the Mac)                             | No warnings |
| The interface builds for a packaged app                           | Yes: 263 KB of JavaScript (81 KB gzipped), 12 KB of styles, as before |
| Anything downloaded                                               | Nothing |

By script, with the test build and scratch folders. The list had three lines: a folder of five course folders, a
folder elsewhere named "Taxes" with the keywords `invoice` and `receipt`, and one of the five courses named alone
with the keyword `mef`:

| Run                                         | Result |
|---------------------------------------------|--------|
| The buttons                                 | Six, in the list's order: the five courses, then Taxes. The course named alone is there once, at its alphabetical place |
| Colours                                     | Each folder has the colour of its place, the same on every card |
| `Invoice_2291.pdf`                          | Taxes is first, tinted and ringed |
| `tp2_mef.docx`                              | The course with the keyword `mef` is first, tinted and ringed |
| `phys_notes.pdf`, `Chimie devoir 4.docx`    | Named by a short form and whole, as before |
| The summary of older downloads              | "1 Chimie, 1 Taxes, 1 other", each in its folder's colour |
| A click on Taxes                            | The file is in the folder elsewhere. The line says Taxes, with its dot. Undo brings it back |
| A folder not on the list, asked for directly | Refused: "Old course is not one of Sift's folders. Nothing was moved." |

**Not checked:**

- **By hand,** beyond Jerry's first try. See below.
- **A line whose folder is gone while others are there,** in the app. Unit tested.
- **Windows,** beyond the linter.

### To try by hand

1. Change `settings.json` as the next point says, and restart Shelf. Before that, the Sift tab says that it does
   not know `school_folder`: that is expected.
2. The same course folders as before, in the same order.
3. Add a line for a folder elsewhere, with a name and a keyword. Restart. Its button is last, in a colour of its
   own. A file with the keyword in its name has it first.
4. File one there, then Undo.

### Choices made to get it built, all open

- **No conversion of `school_folder`.** A settings file that still has it is reported in the Sift tab, as any key
  Sift does not know. The line is changed by hand, once.
- **`name` and `keywords` on a line with `inside` are ignored,** without a word.
- **A line whose folder is gone is passed over without a word,** as long as another line gives a folder. Jerry met
  it on the first try, with a path that did not exist. An orange line at the top of the Sift tab was built for
  it, then taken out the same day: Jerry wants it said in the settings window, not in the panel. Until the window
  is built, nothing says it.
- **Two paths that lead to the same folder** (a path with `..`, a link) count as two folders. Paths are compared as
  written, after `~`.
- **Two folders can have the same name.** Their buttons then read the same. The tooltip tells them apart.
- **The reason in the action log** is still "You chose" and the folder's own name, not the name on its button.
- **A change by hand to the list needs a restart,** as for the rest of Sift's part.
- **With more than eight folders,** the ninth has the first one's colour.

### Open points

- **The settings window** was next, and was built the same day: see
  [the next section](#step-2-the-settings-window-28-nov-2026). Its design was agreed on 28 Nov 2026 over two
  mock-ups, kept in [docs/settings](settings/README.md).
- **How the panel hints at a missing folder** (agreed 28 Nov 2026, built with the settings window): an orange
  dot on the gear, and nothing else in the panel. The sentence and the path are on the folder's card in the
  settings window, with an orange dot next to "Sift" in its sidebar.
- **The folder picker is `rfd`** (agreed 28 Nov 2026). Counted in a scratch copy of the project before it was
  downloaded: `rfd` 0.18.0 without its default features adds 2 packages to `Cargo.lock` (itself and
  `objc2-uniform-type-identifiers`). The Tauri dialog plugin adds 3 (itself, `tauri-plugin-fs` and `rfd`).
- **Moving between disks.** Still refused. More likely to be met now that a folder can be anywhere.

## Step 2, the settings window (28 Nov 2026)

The window that sets Shelf up, so that `settings.json` no longer has to be edited by hand. Built from the second
mock-up ([docs/settings](settings/README.md)) and from the README's section "The settings window", which has every
decision. This section says what was built, how it was checked, and what is still open.

### What was built

- **A second window,** 640 by 480, fixed. It is made when opened and gone when closed. It loads the same page as
  the panel: the page asks which window it is in, and draws the settings (`src/main.tsx`).
- **Two ways in.** "Settings…" in the tray menu, which is there even with every module off, and a gear in the
  panel's header. Asked for while open, the window comes to the front.
- **On macOS** the page goes to the top of the window, with the three round buttons over the sidebar. The top
  44 points of the sidebar and of the page move the window. On Windows the system's title bar is kept.
- **General.** A switch per module, with a line and a Restart button while what the file says is not what runs.
  The themes as pictures, one row for light mode and one for dark mode. A click shows at once.
- **Sift.** The list of folders as cards, the watched folder, and how long a hidden file stays hidden.
- **A card:** "This folder" or "Folders inside", a name to type over, keywords, arrows and an X that show under
  the pointer, and a handle under the icon to drag it by. A folder of folders shows its buttons in their
  colours. A click on one opens its keywords under it.
- **Adding a folder:** the system's picker (`rfd`), or a folder dropped on the list. Dropped on the watched
  folder, it becomes the watched folder.
- **Storage.** Shelf's three files with their sizes, what is in the two that grow, Clear with its warning, and
  Show in Finder.
- **Sift takes a change at once.** After each change the core reads Sift's part of the file again, and tells
  every window. The open panel looks at its lists again and takes a new theme.
- **A folder that is not there.** Sift says for each line of the list whether it could be used
  (`folders.rs`). Before, it kept only the first problem. The card says so in orange. "Sift" in the sidebar and
  the gear in the panel get an orange dot.
- **The Sift tab** says "Open Settings" where it said "Show settings.json". Its hints name Settings, not the
  file.
- **In the code:** `settings_window.rs` (the window, General, the picker), `storage.rs` (Shelf's own files),
  `modules/sift/setup.rs` (Sift's page, in plain Rust), `src/settings/` (the frame, General, Storage) and
  `src/sift/SiftSettings.tsx` with `FolderCard.tsx`.
- **The test aid** can open the window (`settings`, `settings sift`), close it, run a script in its page
  (`eval-settings`), and `state` says its size and whether a picker hangs from it.

### Checks

| What                                                                    | Result |
|-------------------------------------------------------------------------|--------|
| Rust unit tests                                                         | 91 pass: 87 from before, plus 4 for Sift's page. Two more only run when asked for |
| Linter with and without the test aid, formatter, TypeScript check       | No warnings |
| The linter for Windows (from the Mac)                                   | No warnings |
| The interface builds for a packaged app                                 | Yes: 282 KB of JavaScript (86 KB gzipped), 263 before. 21 KB of styles, 12 before |
| Anything downloaded                                                     | `rfd` 0.18.0 and `objc2-uniform-type-identifiers` 0.3.2, with Jerry's yes. 2 packages in the lock file, as counted |

The four new tests: keywords for a found folder are saved as a line of their own and read back under its button, a
folder that is not there is said on its card, a folder is added once and a file is refused, and settings that
cannot be read are said and never written over.

The look was checked without the screen: the built page in headless Chrome, with a small script standing in for
the core and made-up folders. Looked at: the three pages on Dawn, Sift on Dusk with a folder gone, the `system`
theme in light and in dark, the keywords open under a found folder, Clear with its warning, the panel's gear with
its dot. That is Chrome's engine, not the one the app uses on macOS.

By script in the app, with the test build, a scratch data folder and scratch folders:

| Run                                             | Result |
|-------------------------------------------------|--------|
| No folder on the list                           | The Sift tab says so, with "Add one in Settings, under Sift." and the button Open Settings |
| The button                                      | The window opens on Sift's page: 640 by 480, not resizable, on the panel's theme |
| Two folders and a file dropped on the list      | The list lights up while they are held over it. Two cards, each "This folder". Under the list: "a file.txt is not a folder." The file has two lines |
| "Folders inside" on the first                   | Its four folders are four buttons, in their colours. The other card's colour moves to the fifth place |
| Keywords under a found folder                   | Enter keeps a word and the field stays for the next. A word typed twice, in capitals, is kept once. Escape drops what was typed. The file has a line of its own for that folder, right after the folder it is in |
| A name, and a keyword left by a click elsewhere | Both kept. The file has `name` and `keywords` on that line |
| The panel, with no restart                      | Its cards have the five buttons at once. A file with the new keyword in its name has that folder first |
| A folder the list already has, dropped again    | Refused: "Taxes 2026 is already on the list." |
| The arrow, then dragging a card to the top      | The order changes in the file each time, once per drag, when the card is let go. The found folder's keyword line moves with the folder it is in. The panel's buttons follow, with their new colours |
| 3 months, and a folder dropped on the watched one | `hide_days` is 90. The panel lists the other folder's files at once |
| A folder on the list is moved away              | Its card is orange: "Not there any more. Sift passes over it until it is back." A dot next to "Sift", and on the panel's gear. Nothing else in the panel is orange. Moved back, both dots go |
| The X on that card                              | The line leaves the file, and both dots go |
| Themes                                          | A click on Latte shows in the window at once, and in the open panel. The file has both names |
| Sift's switch                                   | The file says `false`, the line and the Restart button show, and the sidebar says "Sift off". Switched back, they go |
| Restart Shelf                                   | A new process starts, with Sift off. Sift's page still sets it up. Switched on and restarted, Sift runs again |
| Storage                                         | The three files with their sizes, "1 move" and "1 skipped, 0 hidden". Clear… shows the warning, Cancel takes it away |
| Clear on the list of files put aside            | The file is gone, and the skipped file is a new file again in the open panel |
| Clear on the action log                         | The file is gone, the panel's "filed" line goes, and the filed file stays in its folder |
| A key Sift does not know, written by hand       | Sift's page says which key, with Show in Finder, and nothing else. A change asked for anyway is refused, and the file is untouched |
| A file that is not JSON                         | General and Sift say where the slip is. Storage still lists the files. The Sift tab says the same, with "Fix it in the file, then open Settings." |
| The file fixed by hand                          | Back on Sift's page, the cards are there, and the open panel lists its files again. No restart |
| The window asked for again, with a page         | It stays one window, and shows that page |
| The folder picker                               | It opens as a sheet on the window, and the app does not crash. Closed by closing the window: nobody was there to pick |

Two bugs came out of the run, both fixed: the app did not start (Sift asked for the data folder before the core
had stored it), and the sidebar's dot only came when the window came to the front.

**Not checked:**

- **Anything by hand.** See the list below. The scripted run cannot see the window.
- **The look in the app.** The pictures are from Chrome. Where the three round buttons sit, and the material
  behind the page in the `system` theme, can only be seen in the app.
- **Whether the window comes to the front and takes the keyboard.** The Mac's screen was asleep during the run,
  and the window said it was not in front. The code asks for it.
- **Typing and pasting in a field with a real keyboard.** The script set the fields' text.
- **A real folder dragged from Finder.** The drop was simulated, as for the shelf.
- **Picking a folder in the picker.**
- **"Use Downloads".** Not clicked, so that no session reads the real Downloads. Unit tested.
- **The two Show in Finder buttons.** Not clicked, so as not to leave Finder windows open.
- **The entry in the tray menu, and its shortcut.** The script calls what the entry calls.
- **Restart under `pnpm tauri dev`.** The run used the built app. Under the dev command, the restart may end it.
- **Dark mode in the app.** The Mac was in light mode. Dark was looked at in Chrome.
- **Windows,** beyond the linter.

### To try by hand

With `pnpm tauri dev`. Jerry's own settings have a line for a folder that does not exist, which makes a good
first test.

1. **The gear** in the panel's header. It should have an orange dot. A click opens the window on Sift's page,
   in front, on the panel's theme.
2. **The window.** The three round buttons in the sidebar's top: are they centred in their room? Drag the window
   by the top of the sidebar and by the page's name. The red button closes it.
3. **The card of the folder that is not there:** orange, with its sentence, and a dot next to "Sift". Take it
   off with the X: both dots should go.
4. **Add folder…** The picker should hang from the window. Pick a folder. Then drag one from Finder onto the
   list, and one onto the watched folder.
5. **A card.** Type a name, add a keyword, remove one. Paste into a field with ⌘V. The arrows and the X show
   under the pointer. In the keyword field: a text pointer over it, a blinking caret, and the X in it ends it
   without the word.
6. **A folder of folders.** Click one of its buttons, add a keyword under it, and look at `settings.json`.
7. **The order.** The arrows, then drag a card by the handle under its icon. Does it follow the pointer well?
8. **The panel at the same time.** With the panel open on Sift, change the list: the cards should follow.
9. **General.** Click the themes: the window and the panel should change at once. Switch Sift off: the line and
   the Restart button. Restart, and look at what the dev command does.
10. **Storage.** The sizes, Clear… and its warning, Show in Finder.
11. **The tray menu:** "Settings…", with ⌘, next to it.

### Choices made to get it built, all open

The README lists them, under "The settings window". The ones about the code:

- **The page counts the buttons and their colours itself,** from the cards. The core gives the cards in the
  list's order, with the folders found inside each.
- **The page sends the whole list of cards back** at each change, and the core turns it into lines. A page
  changes one thing at a time, and each change waits for the one before it.
- **A change from the page is trusted as the shelf's drop is:** the page names the folder to add by its path.
  The core checks that it is a folder.
- **The picker is asked for on the main thread and waited for elsewhere,** as macOS wants. The main thread
  stays free while it is open.
- **The window is made on a thread of its own,** from the tray menu too. Tauri's notes say that making a
  window on the main thread can lock the app on Windows.
- **The three round buttons are placed by a number** (14 and 30 points), worked out from the 44 points the
  page leaves. To be looked at in the app.
- **The log's text in Storage says "Every move Shelf made",** not "Sift": the log is the core's.
- **The size of a file is "Empty" when it is not there.**
- **The mock-up did not draw three states,** built in its orange line: settings that cannot be read, a watched
  folder that is gone, and the line under the list for a folder that was refused. Jerry looked at the pictures
  and kept them as built.

### Open points

- **After Restart, the settings window is closed.** Opening it again by itself would need the new process to
  know it was asked for.
- **Under `pnpm tauri dev`, Restart** was not tried.
- **A module's switch needs a restart.** Starting or stopping a module while Shelf runs would touch the tray
  menu and the panel's tabs.
- **A line of the list written by hand before the folder it is in** is offered at that earlier place. Once the
  window saves the list, its keywords are written after that folder, and it takes its alphabetical place.
- **Two lines for the same folder,** written by hand, are two cards. The window refuses to add a folder twice.
- **The dot on the gear is looked up when the panel opens.** A folder removed while the panel is open shows at
  the next opening, or at the next change of a setting.
- **The watcher and the notification** are next, in that order. Each is Jerry's call first.
