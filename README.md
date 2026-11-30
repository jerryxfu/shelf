# Shelf

A desktop assistant for macOS and Windows, built from modules. It runs in the background, keeps files
where they belong, and gives you a place to hold files before you do something with them. A local AI
model is one of its modules, so nothing you sort ever leaves the machine.

> **Status (29 Nov 2026).** On macOS: a tray icon, a floating panel with two tabs (Shelf and
> Sift), and a settings window. Sift lists the downloads and files one with a click, with Undo.
> It notices a file the moment it arrives: the menu bar icon gets a dot, and a notification
> offers to file it when its name names a folder. It is small and light: a 3.7 MB app, 15 MB of
> memory when idle. On Windows it builds but has never been run. Next for Sift: the AI module.
> How it is built, tested and measured is in [docs/prototype-notes.md](docs/prototype-notes.md).

## Why

- Downloads, screenshots and the Desktop pile up, mostly with school files: lab handouts, notes,
  assignments.
- Local AI is weak next to frontier models at hard reasoning, but it is free, private and can run all
  day. "Which folder does this file belong in?" is a job a small local model does well.

## Goals

1. **Nothing piles up.** A file ends up in the right folder with almost no effort.
2. **Everything is visible and reversible.** Every action is logged with its reason and can be undone
   in one click.
3. **It adapts.** It reads the folders that exist today and learns from corrections.
4. **It is a platform.** A small core plus modules. New abilities are new modules.
5. **It stays local.** File contents go only to a model running on this machine.
6. **It runs on macOS and Windows.**
7. **It is lightweight.** Small installer, low memory when idle, nothing running that is not needed.
8. **Friends can use it.** It works with no AI and no setup. Each module can be switched on or off,
   so someone who only wants Expedite sees only Expedite.

## Modules

| Module       | What it does                                                                 | Status    |
|--------------|------------------------------------------------------------------------------|-----------|
| **Sift**     | Sorts new files (Downloads first, then Desktop screenshots) into folders      | Half done |
| **Shelf**    | A drop spot that holds files until you act on them                           | Prototype |
| **Expedite** | Sends what is on the shelf as an [Expedite](https://jerryxf.net/expedite) drop | Planned   |
| **AI**       | Gives the other modules a local model to ask. The model can be swapped        | Planned   |
| **Pin**      | Keeps a chosen window on top of the others. Windows only                      | Planned   |

- **Modules are built into the app,** not loaded from outside. Each one lives in its own folder,
  with its name and the systems it supports.
- **Each module can be switched on or off** in the settings. A module that is off starts nothing.
- **A module is hidden on a system it does not support.** macOS gives apps no supported way to keep
  another app's window on top, so Pin is hidden there.
- **AI is optional.** Without a model, Sift still files with one click.

### Sift

The plan:

- **Trigger:** a new file appears in the watched folder. Half-finished downloads are skipped.
- **Clues:** file name, type, the first page or so of text, and the URL it was downloaded from.
- **Decision:** the model gets the clues and the folder list, and returns a folder, an optional
  new name, a confidence and a one-line reason.
- **Action:** high confidence moves the file and shows a notification with Undo. Low confidence asks.
- **Starts in suggest-only mode.** Auto-move is switched on once it has earned trust.
- **Without a model, Sift reads names only.** It offers every folder, with the ones the file's
  name names first. This is what is built today.

Rules Sift follows:

- **Never deletes, never overwrites.** It only moves and renames.
- **Renames only when it clearly helps,** and the original name always stays in the new name.
- **Files only into the folders on its list.** The page cannot name any other folder.
- **Handles French and English** file names and contents.

The Sift tab, as built. Its six mock-ups are in [docs/sift](docs/sift/README.md):

- **Two tabs in the panel's header,** Shelf and Sift, with the number of new files next to Sift.
  The panel is 320 by 460. With one of the two modules off, there are no tabs.
- **One card per file:** its picture as Finder shows it, its name, its kind, size and when it
  arrived. On the right: Skip, and Show in Finder.
- **The folder buttons are under the name,** best guess first. Only the first row shows. A
  button at its end, such as "+2", unfolds the rest.
- **Each folder has a colour,** given by its place in the list. There are eight, then they start
  again. A folder the file names is tinted and ringed in its colour.
- **After a click on a folder** the card becomes one line: the name, the folder, Undo, and Show
  in Finder. The line lasts until the panel closes.
- **Two steps to put a file aside,** and neither touches the file:
  - **Skip** means "later". The file becomes a line with Hide and Undo until the panel closes.
    From then on it is with the older downloads.
  - **Hide** means "not for a while". The file goes under a "Hidden" divider at the end of the
    older downloads. It comes back by itself after 6 months, or what the settings say.
- **Older downloads are a summary at the bottom:** a donut, and how many name each folder. The
  strip is a button that pulls them all up over the panel. Hide all is there, with its Undo.
- **When a move cannot be done** the card says why in one line, and nothing is renamed or
  replaced: a file of the same name is already there, the folder is on another disk, or it is gone.
- **Files dropped on the panel go on the shelf,** whichever tab shows.

The watcher, as built:

- **Sift watches the watched folder all the time it runs,** with the system's own watcher. While
  nothing changes, nothing runs. With Sift switched off there is no watcher.
- **An open panel shows a new file with no click,** in under half a second, and the number next
  to Sift is right whichever tab shows. A closed panel reads the folder when it opens.
- **A burst of changes is one update:** once nothing has changed for 0.3 s, and 2 s after the
  first change at the latest.
- **The menu bar icon has a dot while a new file waits,** panel open or closed. It goes when the
  last new file is filed or put aside. On macOS the dot is in the menu bar's own colour.
- **Half-finished downloads and hidden files are passed over,** however often they change.
- **Only the watched folder itself is watched,** not the folders inside it, nor the folders to
  file into.
- **A change of the watched folder in the settings moves the watcher at once.**
- **A watched folder that is not there is not watched.** The tab says so. Sift tries again each
  time the panel opens or looks, and each time a setting changes.

The notification, as built. On macOS only for now:

- **Only when Sift has a guess:** the file's name names exactly one folder, whole, by a short
  form or by a keyword. A file that names no folder, or two, gets the dot alone.
- **It says** the file's name and "New in Downloads. Looks like Physique." It makes no sound.
- **Its button, "Move to Physique", files the file.** The button shows when the pointer is over
  the notification. Then a second one says "Moved to Physique", with an Undo button.
- **A click on the notification itself opens the panel on the Sift tab.** macOS brings Shelf to
  the front for such a click. A click on a button does not.
- **A burst of files is one notification,** and only if one of them has a guess. With several,
  it is a summary with no button: "3 new files in Downloads. 2 look like Physique, 1 looks like
  Chimie."
- **A file is announced once.** Never when Shelf starts, never while the panel is open, never
  for an older download or a file put aside, and not again when Undo puts it back.
- **A notification about a file that is no longer new is taken away:** filed in the panel, put
  aside, or gone.
- **When a move cannot be done,** a notification says why, in the line the panel would show.
- **macOS asks once** whether Shelf may send notifications. Until the answer is yes, there are
  none.
- **Only the built app can post.** Under `pnpm tauri dev` there are none: macOS wants a real app.

When a file "arrived":

- **On macOS it is the moment the file was put in the folder,** the "Date Added" Finder shows. So
  an old file copied or moved into Downloads is a new file.
- **Undo gives a file its old moment back.** It takes its place in the list again, and does not
  count as new because it came back.
- **On Windows it is still the date the file was made.** Windows keeps no date added.

What a colour means, everywhere:

- **The accent blue:** the number of new files. **Green:** done.
- **Orange:** something did not work, or needs a look.
- **Red:** the warning before something is cleared for good.
- **A folder's colour:** where a file goes.

Themes: one for when the system is in light mode and one for dark mode. `system`, the default, is
the system's own look. For light: `dawn`, `blush`, `glacier`, `latte`. For dark: `dusk`,
`burgundy`. Dawn and Dusk are Shelf's own. The others, the spinner and the Shimmer come from
Jerry's site (jerrydev). Any loading animation Shelf gets later comes from there too.

How a folder's name is found in a file's name. Case and accents never count:

- **Whole,** word for word: `Physique - labo 3.pdf` names Physique.
- **A short form:** a word of 4 letters or more that starts the folder's name. `phys_labo3.pdf`
  names Physique.
- **Letters in order inside one word,** 3 or more, from the same first letter: `physq notes.pdf`.
  This one only moves the folder to the front. The file does not count as naming it.
- **A folder name of 3 letters or fewer,** such as TOK, is only found whole. `tokyo.pdf` does
  not name it.
- **A keyword,** when the folder has some: found whole, it names the folder as the folder's own
  name would. Never by a short form: with the keyword `stage`, `backstage.pdf` names nothing.

Where Sift files: a list of folders, so it is not only for school.

- **A line of the list is one of two things.**
  - **A folder of folders:** every folder inside it is a button, read from the disk each time.
    A new school session is one changed path.
  - **One folder:** with a name for its button if its own does not suit, and keywords.
- **The buttons follow the list.** The folders found inside a folder are in alphabetical order.
- **A folder that two lines give is one button,** at the place of the first. The line that names it
  alone says its name and keywords. That is how one course among the others gets keywords.
- **A line whose folder is not there is passed over.** Sift only stops, and says so, when the
  list gives no folder at all.
- **A move to another disk is refused.**

### The settings window

Its two mock-ups are in [docs/settings](docs/settings/README.md).

- **A window of its own,** 640 by 480, fixed, not a view in the panel: settings need room and
  typing. A panel that grows to hold them was considered and dropped: a settings window is what
  apps do on both systems, and the panel sits under the tray icon, with little room to grow.
- **Two ways in:** "Settings…" in the tray menu (⌘, or Ctrl+,), and a gear in the panel's header.
- **Three pages in a sidebar:** General, Sift, Storage. A later module gets a page of its own.
- **No Save button.** A change is kept at once, and Sift takes it with no restart.
- **The window wears the panel's theme.**
- **General:** each module with a switch, and the themes as pictures to click. A switch counts
  from the next start: the page says so, with a Restart button.
- **Sift:**
  - **The list of folders,** one card per line: "This folder" or "Folders inside", the name on
    the button, and its keywords. A new folder goes at the end, as "This folder".
  - **The folders found inside a folder are drawn as the buttons they will be.** A click on one
    opens its keywords under it.
  - **Adding a keyword:** "+ keyword" turns into a field with an X. Enter keeps the word and
    asks for the next. Escape and the X end without it. A click elsewhere keeps it.
  - **The order is changed by arrows or by dragging** the handle under the folder's icon. A
    dragged card follows the pointer, and the others slide out of its way.
  - **A folder is added with the system's folder picker, or by dropping it on the list.** One
    the list has already is refused, in one orange line under the list. So is a file.
  - **The watched folder:** Downloads unless another is chosen or dropped on it.
  - **Notifications:** one switch, "Tell me when Sift has a guess". On by default. If macOS
    does not let Shelf send them, the page says so in orange.
  - **How long a hidden file stays hidden:** 1 month, 3 months, 6 months or never.
- **Storage:** each of Shelf's own files with its size. The action log and the list of files put
  aside have a Clear button, which first says in red what clearing does.
- **Something to look at is said in orange,** and only here, never in the panel:
  - A folder that is not there, on its card. The same for the watched folder.
  - The action log or the list of files put aside, once it passes 1 MB, on its line in Storage.
  - The page's name in the sidebar and the gear in the panel get an orange dot.
  - Settings that cannot be read take the place of the page's controls, with a button that
    shows the file. Nothing is written until the file is fixed.
- **Every page reads its part again when the window comes to the front,** so a folder removed
  in Finder, or a file fixed by hand, shows without closing the window.

The settings file, for the day it has to be read or fixed by hand:

```json
"modules": { "shelf": true, "sift": true },
"sift": {
  "folders": [
    { "inside": true, "path": "~/School/Autumn" },
    { "keywords": ["invoice", "receipt"], "name": "Taxes", "path": "~/Documents/Taxes 2026" }
  ],
  "hide_days": 180,
  "notify": true,
  "since": "2026-11-27T05:12:53Z",
  "watched_folder": ""
},
"theme": { "dark": "system", "light": "system" }
```

- `folders`: in a line, only `path` is needed. `inside` says that the folders in it are the
  ones to file into. `name` and `keywords` are for a folder named alone.
- `watched_folder`: empty means Downloads.
- `since`: the moment Sift was first switched on. Sift writes it itself. A file that arrived
  after it is new. One that was there before is an older download.
- `hide_days`: 0 means for good.
- `notify`: whether a notification says so when a new file has a guess.
- A key Sift does not know is said as an error, so that a slip in a name is not ignored.

### Shelf and Expedite

- The shelf is a place to drop files from anywhere and pick them up later.
- Expedite is the first action on shelved files: drop files, click send, get a code and a link.
- The [Expedite CLI](https://github.com/jerryxfu/expedite-cli) already does the upload and prints the
  drop's code on standard output, so the module can call it or use the same API.

### Ideas for later

- Clean up an existing folder on request, with a plan to review before anything moves.
- Find a file by describing it ("the physics lab handout from last week").
- Summarize a document when it arrives, or pull due dates from a syllabus.
- Create the course folders when a new session starts.
- A sort button for Sift's folder buttons: alphabetical or last modified.
- A click on one part of the donut shows only that folder's older downloads.
- Choosing each folder's colour, and an accent colour that follows the theme.
- A theme that drifts slowly, as on Jerry's site.

## Architecture

```
trigger  ->  gather context  ->  ask the AI module (optional)  ->  propose or act  ->  log
```

- **Core:** module loading, settings, the action log with undo, notifications, the tray or menu bar
  icon. All of it is Rust, in one process.
- **Settings:** one JSON file, `settings.json`, owned by the core. `"modules"` says which modules
  are on. A module's own values are under its id, such as `"sift"`: the core keeps them without
  knowing what is in them, so a module can add a value without the core changing.
- **Action log:** kept by the core and shared by all modules. One text file, `actions.jsonl`, with
  one line per action. Undo moves the file back, and refuses if something is in the way.
- **Where Shelf's own files are:** `~/Library/Application Support/net.jerryxf.shelf/` on macOS,
  `%APPDATA%\net.jerryxf.shelf\` on Windows. Sift's list of files put aside, `sift-aside.json`,
  is there too.
- **Interface:** one floating panel, where the shelf and Sift each have a view, and the settings
  window. Both are the same web page: it draws one or the other.
- **AI module:** talks to an OpenAI-compatible local server (LM Studio at `http://localhost:1234`).
  Changing the model is a setting.
- **Core logic has no UI code in it,** so the interface can change without rewriting the modules.

### Framework: Tauri 2

- **One codebase for macOS and Windows:** a Rust core and a web interface.
- **No bundled browser.** It uses the system web view (WKWebView on macOS, WebView2 on Windows), so
  the installer stays small.
- **Idle cost is low.** Until a window is first opened only the Rust process runs (15 MB).
  Windows are created when shown and destroyed when hidden. After the first one, two small helper
  processes of the web view stay until the app quits (39 MB in all with nothing open). On macOS,
  once the settings window was used with the panel open, the panel is hidden and not destroyed.
- **The two web views are different engines,** so the interface is tested on both systems.
- **Tray, menus, notifications and dialogs are the system's own.**

Considered and set aside: Kotlin Multiplatform with Compose (JVM memory use), native Swift plus a
separate Windows app (every interface feature built twice), Wails 3 (not yet stable).

The riskiest part was a floating panel that does not steal focus and that files can be dragged
into and out of. Both rely on plugins (`tauri-plugin-drag` and, on macOS only, `tauri-nspanel`).
It passed on macOS on 25 Nov 2026, by script and by hand, so the Swift fallback is not needed.

- **To run it:** `pnpm install`, then `pnpm tauri dev`.
- **Windows:** it builds on GitHub into an `.exe` and a 1.2 MB installer
  (`.github/workflows/windows.yml`, started by hand). What to try there:
  [docs/windows-checklist.md](docs/windows-checklist.md).

What comes next:

1. The AI module, plugged into Sift.
2. The notification on Windows, once Shelf has run there.

Testing on Windows can be done at any point.

### Model notes

Tested on a MacBook Pro M5 Pro with 64 GB, in LM Studio:

- A small model (about 4B, around 3 GB) should be enough for sorting. Candidates: Gemma 4 E4B,
  Qwen 3.5 4B. Both handle French.
- Cap the reply length and ask for structured (JSON) output. Qwen3.8 27B spent 20 minutes "thinking"
  on one question without answering until a token cap was added.
- **Turn thinking off for Sift.** It made a 3-second answer take a minute or more. LM Studio's chat
  API has no thinking switch for the Qwen models tested. What worked: the raw `/v1/completions`
  endpoint with a hand-written prompt that ends in an empty `<think></think>` block.
- Qwen3.6-35B-A3B runs at about 64 tokens per second, Qwen3.8 27B at about 9.5, with similar answers
  on the tasks tried. Qwen3.6-35B-A3B is the everyday model on the development Mac.

## Open decisions

None of these blocks the first version of Sift.

- **Which small model** Sift uses by default.
- **Auto-move or ask first,** and the confidence needed for auto-move.
- **How Expedite is included:** bundle the CLI, or write the upload again in Rust.
- **A Trash button on each Sift card.** Wanted, and left for later. The card has room for it,
  next to Show in Finder. It would turn the rule "never deletes" into "never deletes for good",
  and it likely needs a new library.
- **The action log is only cleared by hand,** in the settings window. A move takes about
  200 bytes, and Undo needs its line. Nothing clears it by itself.
- **Is a module the settings file does not mention on or off?** Today it is on, and Shelf adds
  the missing line to the file at the next start. Proposed: keep it.
- **The smaller choices and the open points,** listed in [docs/prototype-notes.md](docs/prototype-notes.md).
