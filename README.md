# Shelf

A desktop assistant for macOS and Windows, built from modules. It runs in the background, keeps files
where they belong, and gives you a place to hold files before you do something with them. A local AI
model is one of its modules, so nothing you sort ever leaves the machine.

> **Status:** the first prototype passes on macOS: a tray icon and a floating shelf panel that
> files can be dragged into and out of. It is small and light (a 3.3 MB app, 15 MB of memory when
> idle) and feels native, so Tauri stays. On Windows it builds but is untried. The core pieces
> that modules need are built too (26 Nov 2026): the list of modules, settings, and the action log
> with undo. The shelf is the first module. **Sift is the second, half built:** the panel has a
> Sift tab that lists the files in Downloads and files one with a click, with Undo. Jerry tried it
> by hand on 27 Nov 2026, and its view was redesigned from that (28 Nov 2026): cards with Finder's
> previews, a colour per course, Skip and Hide, a summary of the older downloads, and themes. The
> new view was checked by script, and Jerry tried it by hand on 28 Nov 2026: it works, with two
> small changes. The same day Sift stopped being only for school: it files into a list of folders
> that the person sets. **The settings window is built** (28 Nov 2026): it sets the modules, the
> theme and Sift's folders, with no file to edit by hand. It was checked by script, and is to be
> tried by hand. Still to come for Sift: noticing a file the moment it arrives, and the
> notification. See [docs/prototype-notes.md](docs/prototype-notes.md). The rest of this file records what has been
> decided and what is still open.

## Why

- Downloads, screenshots and the Desktop pile up, mostly with school files: lab handouts, notes,
  assignments.
- Local AI is weak next to frontier models at hard reasoning, but it is free, private and can run all
  day. "Which folder does this file belong in?" is a job a small local model does well.

## Goals

1. **Nothing piles up.** A school file ends up in the right course folder with almost no effort.
2. **Everything is visible and reversible.** Every action is logged with its reason and can be undone
   in one click.
3. **It adapts.** It reads the folders that exist today (they change every session) and learns from
   corrections.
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
| **AI**       | Gives the other modules a local model to ask. The model can be swapped        | First     |
| **Pin**      | Keeps a chosen window on top of the others. Windows only                      | Planned   |

- **Modules are built into the app,** not loaded from outside. Each one lives in its own folder,
  with a short description: its name and the systems it supports. That keeps a module
  self-contained, so adding or removing one touches little else.
- **Each module can be switched on or off** in the settings. A module that is off starts nothing.
- **A module is hidden on a system it does not support.** macOS gives apps no supported way to keep
  another app's window on top, so Pin is hidden there.
- **AI is optional.** Modules that do not need it keep working when no model is running. Without a
  model, Sift still files with one click (see below).

### Sift

- **Trigger:** a new file appears in a watched folder. Half-finished downloads are skipped.
- **Clues:** file name, type, the first page or so of text, and the URL it was downloaded from.
- **Decision:** the model gets the clues and the current folder list, and returns a folder, an
  optional new name, a confidence and a one-line reason.
- **Action:** high confidence moves the file and shows a notification with Undo. Low confidence asks.
- **Starts in suggest-only mode.** Auto-move is switched on once it has earned trust.
- **New files show in the floating panel,** in a Sift view next to the shelf. Each one is a row with
  the folders from Sift's list as buttons. One click files it. A plain notification says that a
  file is waiting.
- **Without a model, Sift reads names only.** It offers every folder, with the ones the file's
  name names first. This is built first.
- **With a model,** the same row arrives with one folder already picked, and the reason.

The Sift view, decided on 27 and 28 Nov 2026 over six mock-ups, after Jerry tried the first one by
hand. It replaces the view of 26 Nov. The mock-ups are kept in [docs/sift](docs/sift/README.md):

- **Two tabs in the panel's header,** Shelf and Sift. The number of new files is next to Sift, in
  the accent colour.
- **The panel is 320 by 460,** for both tabs.
- **One card per file.** Its picture as Finder shows it (34 points), its name, and under the name
  its kind, size and when it arrived. On the right: Skip, and Show in Finder (a magnifying glass).
- **The folder buttons are under the name,** best guess first. Only the first row shows. A small
  button at the end of the row says how many more there are, such as "+2", and unfolds them.
- **Each folder has a colour:** a dot on its button. A folder the file names is tinted and ringed
  in its colour. Colours are given by a folder's place in the list, so adding one at the end
  leaves the others' colours alone. There are eight, then they start again.
- **After a click on a folder** the card becomes one line: the name, the folder it went to, Undo,
  and Show in Finder, which shows the file in its new place.
- **Two steps to put a file aside,** and neither touches the file:
  - **Skip** means "later". It is on a new file. The file becomes one line with Hide and Undo
    until the panel closes. From then on it is with the older downloads, as a normal card.
    Undo is at the right end, where Skip was: a double click on Skip changes nothing.
  - **Hide** means "not for a while". It is on that line and on every older download. The file
    goes at once under a "Hidden" divider at the very end of the older downloads, as one line with
    Show. It comes back by itself after 30 days, as an older download.
  - **Undo of a skip has no countdown.** It lasts until the panel closes, as for a filed file.
- **Older downloads are a summary at the bottom:** a donut with their number in the middle, and
  next to it how many name each folder, then "other", then "hidden". The whole strip is a button
  that pulls them all up over the panel.
- **Hide all** is in that sheet. Once clicked it turns into its own Undo, until the panel closes.
- **What a colour means.** The accent blue: the number of new files. Green: done. Orange: the
  line that says a move did not work. A folder's colour: where a file goes.
- **Themes.** One for when the system is in light mode and one for dark mode. `system`, the
  default, is the system's own look. For light: `dawn`, `blush`, `glacier`, `latte`. For dark:
  `dusk`, `burgundy`. Dawn and Dusk are Shelf's own and its main two. The others come from
  Jerry's site. A theme stands still: the drifting of the site's was left out, since the panel is
  small. It may come back if it makes a difference.
- **Waiting.** A spinner and the Shimmer, both from Jerry's site (jerrydev). Any loading
  animation Shelf gets later comes from there too.
- **How new files are noticed:** for now, Sift looks at the folder each time the panel opens. The
  watcher and the notification come after.

How a folder's name is found in a file's name (28 Nov 2026). Case and accents never count:

- **Whole,** word for word: `Physique - labo 3.pdf` names Physique.
- **A short form:** a word of 4 letters or more that starts the folder's name. `phys_labo3.pdf`
  names Physique.
- **Letters in order inside one word,** 3 or more, from the same first letter: `physq notes.pdf`.
  This one only moves the folder to the front. The file does not count as naming it.
- **A folder name of 3 letters or fewer,** such as TOK, is only found whole. `tokyo.pdf` does
  not name it.
- **A keyword,** when the folder has some: found whole, it names the folder as the folder's own
  name would. Never by a short form: with the keyword `stage`, `backstage.pdf` names nothing.

Where Sift files (decided 28 Nov 2026, Jerry's idea). It was one school folder, in which Sift took
the `Session N` folder with the highest number. Now it is a list, so Sift can send a download to
any folder and is not only for school:

- **A line of the list is one of two things.**
  - **A folder of folders** (`"inside": true`): every folder inside it is a button, read from the
    disk each time. A new school session is one changed path.
  - **One folder:** with a name for its button if its own does not suit, and keywords.
- **The buttons follow the list.** The folders found inside a folder are in alphabetical order.
- **A folder that two lines give is one button,** at the place of the first. The line that names it
  alone says its name and keywords. That is how one course among the others gets keywords.
- **A line whose folder is not there is passed over.** Sift only stops, and says so, when the
  list gives no folder at all. The settings window is where a missing folder is said, on the
  folder's card. The panel only gets an orange dot on its gear (both decided 28 Nov 2026).
- **A move to another disk is still refused,** as before. With folders anywhere, that will show
  more often.

How it is built for now. These were chosen to get it working, and each is open:

- **Sift's settings** are under `"sift"` in `settings.json`, and the theme under `"theme"`:

  ```json
  "sift": {
    "folders": [
      { "inside": true, "path": "~/School/Autumn" },
      { "keywords": ["invoice", "receipt"], "name": "Taxes", "path": "~/Documents/Taxes 2026" }
    ],
    "hide_days": 30,
    "since": "2026-11-27T05:12:53Z",
    "watched_folder": ""
  },
  "theme": {
    "dark": "system",
    "light": "system"
  }
  ```

  - `folders` is the list of where Sift files. In a line, `path` is the folder, `inside` says
    that the folders in it are the ones to file into, and `name` and `keywords` are for a folder
    named alone. Only `path` is needed. Until there is a line, the Sift tab says so, and has a
    button that opens the settings window.
  - `school_folder`, from before 28 Nov 2026, is gone. A settings file that still has it is
    reported in the Sift tab as a key Sift does not know. Nothing converts it.
  - `watched_folder` is where new files arrive. Empty means the Downloads folder.
  - `since` is the moment Sift was first switched on. Sift writes it itself, once. A file that
    arrived after it is new. One that was there before is an older download.
  - `hide_days` is how long a hidden file stays hidden. 0 means for good. A settings file from
    before 28 Nov 2026 does not have the line: it counts as 30, and can be added by hand.
  - `theme` names the theme for each mode. It is read each time a window opens, and when it is
    changed in the settings window. A name Shelf does not know counts as `system`.
  - The settings window writes all of this. The file can still be changed by hand: Sift reads
    its part again each time the settings window shows Sift's page, and at each start. A slip
    in the file (a missing comma, a wrong key) is said in the Sift tab and in the settings
    window, and the window never writes over a file it cannot read.
- **Files put aside** are remembered in a file of their own, `sift-aside.json`, next to the
  settings: the skipped ones, and the hidden ones with the moment they were hidden. Deleting that
  file brings them all back. `sift-skipped.json`, from before 28 Nov 2026, is no longer read and
  can be deleted.
- **A filed line and a skipped line last until the panel is closed.** After that a move is still
  in the action log, but nothing in the interface undoes it yet.
- **The previews come from macOS** (Quick Look, the part of the system behind Finder's own).
  They are asked for as rows come into view. On Windows there is a plain drawn icon for now.
- **When a move cannot be done** the row says why in one line, and nothing is renamed or
  replaced: a file of the same name is already in the folder, the folder is on another disk, or
  the folder is gone.
- **The panel opens on the tab used last.** Files dropped on the panel go on the shelf whichever
  tab shows, and the Shelf tab then comes to the front.
- **With one of the two modules off,** the panel has no tabs: only the other module, with its
  name in the header. The tray menu then says Show Sift or Show Shelf to match.

Rules Sift follows:

- **Never deletes, never overwrites.** It only moves and renames.
- **Renames only when it clearly helps,** and the original name always stays in the new name.
- **Touches only folders it was given.** It does not reorganize what is already sorted unless asked.
- **Files only into the folders on its list.** The folders inside a folder are read each time,
  never hard-coded. The page cannot name any other folder.
- **Handles French and English** file names and contents.

### The settings window

Decided on 28 Nov 2026 over two mock-ups, kept in [docs/settings](docs/settings/README.md). Built
the same day, checked by script, and to be tried by hand: see
[docs/prototype-notes.md](docs/prototype-notes.md).

- **A window of its own,** 640 by 480, not a view in the panel: the panel does not take focus, so
  typing in it is awkward. It exists only while it is open.
- **Two ways in:** "Settings…" in the tray menu, and a gear in the panel's header.
- **Three pages in a sidebar:** General, Sift, Storage. A later module gets a page of its own.
- **No Save button.** A change is kept at once. Turning a module on or off takes effect at the
  next start, and the window offers a button to restart.
- **The window wears the panel's theme,** so a click on a theme shows at once.
- **General:** each module with a switch, and the theme for light mode and for dark mode, as
  pictures to click.
- **Sift:**
  - **The list of folders,** one card per line. On the card: "This folder" or "Folders inside",
    the name on the button (for a folder by itself), and its keywords.
  - **The folders found inside a folder are drawn as the buttons they will be,** in their
    colours. A click on one opens its keywords under it.
  - **The order is changed by arrows or by dragging.** The handle to drag by is under the
    folder's icon.
  - **A folder is added with the system's folder picker, or by dropping it on the list.** The
    picker comes from the `rfd` library.
  - **The watched folder:** Downloads unless another is chosen or dropped on it.
  - **How long a hidden file stays hidden:** 14 days, 1 month, 3 months or never.
- **Storage:** each of Shelf's own files with its size. The action log and the list of files put
  aside have a Clear button, which first says what clearing does. The settings file does not.
- **A folder on the list that is not there:** its card says so in orange. "Sift" in the sidebar
  and the gear in the panel get an orange dot. The panel shows nothing else about it.

How it is built. The first six were proposed on 28 Nov 2026 and built as proposed. Each is open:

- **Sift takes a change at once,** with no restart: it reads its part of the settings again.
- **Keywords given to a folder found inside another** are written as a line of their own in
  `"folders"`, as the list already works.
- **The Sift tab's button "Show settings.json"** became "Open Settings".
- **The window's size is fixed.**
- **On Windows** the window has the system's normal title bar. On macOS the sidebar goes to the
  top, with the three round buttons in it.
- **One page for both windows.** The page looks at which window it is in, and draws the panel or
  the settings.

Choices made while building, on 28 Nov 2026. Each is open:

- **The window opens on the page that showed last.** From the Sift tab's button, and from the
  gear when it has its orange dot, it opens on Sift.
- **Every page reads its part again when the window comes to the front,** so a folder made or
  removed in Finder shows without closing the window.
- **A new folder is added at the end, as "This folder".** A folder the list has already is
  refused, in one line under the list. So is a file.
- **A folder is written with `~` for the home folder,** as in the examples above.
- **The line with a found folder's keywords is written right after the line of the folder it is
  in.** With no keyword left, the line goes.
- **A card keeps its name and keywords when it is switched to "Folders inside",** where Sift
  does not use them. A click back on "This folder" finds them again.
- **Taking a folder of folders off the list** takes the keywords of the folders in it too.
- **Keywords of a found folder that is gone** show as a card of their own, which says the
  folder is not there. That is where they can be taken off the list.
- **A button's colour goes by its place,** counted on the cards in the list's order, as in the
  panel. While a card is dragged, the colours follow.
- **Dragging saves once,** when the card is let go. Each other change is saved at once.
- **A folder dropped on the page counts only on the list or on the watched folder.** Each
  lights up while a folder is held over it.
- **Downloads is never written in the file** as the watched folder. Empty means Downloads.
- **A watched folder that is not there** is said in orange on its card, and counts for the dots.
- **The orange dots** come for a folder on the list that cannot be used, for a watched folder
  that is gone, and for settings that cannot be read. Never while Sift is off.
- **The panel's dot is looked up when the panel opens,** and again when a setting changes.
- **A module's switch shows a line, "This takes effect when Shelf starts again",** with the
  Restart button, as long as what the file says is not what runs. Switched back, the line goes.
- **After Restart the settings window is closed.** It is opened again from the tray.
- **A theme clicked in the window shows at once in both windows,** the panel too if it is open.
- **Clearing the action log removes its file.** The next move is number 1 again. An open panel
  drops its "filed" lines, since their Undo has nothing left to go by.
- **Clearing the list of files put aside** brings them all back in Sift at once.
- **Settings that cannot be read** take the place of the page's controls: the page says what is
  wrong, and has a button that shows the file. Nothing is written until the file is fixed.
- **Sift reads its part again each time the window shows Sift's page.** So a file fixed by hand
  counts without a restart: fix it, then come back to the window.
- **"Settings…" in the tray menu shows the shortcut ⌘,** (Ctrl+, on Windows). It works while
  the menu is open, as for any menu of a tray icon.
- **The folder picker hangs from the window's title bar** on macOS (a sheet).
- **Behind the page, in the `system` theme,** macOS shows the same material as behind the
  panel. On Windows the page paints a plain background.
- **Show in Finder, on the Storage page,** shows Shelf's folder with `settings.json` selected.

After Jerry's first try by hand, on 28 Nov 2026:

- **The three states the mock-up did not draw stay as built** (Jerry: "it sounds fine"): settings
  that cannot be read, a watched folder that is not there, and the orange line under the list for
  a folder that was refused.
- **The field "+ keyword" turns into has an X at its right end,** and looks like a keyword being
  typed. The X and Escape end it without the word. Enter keeps the word and asks for the next. A
  click elsewhere keeps it and ends. The mock-up had no X. Jerry: "keep the x".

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
- **Settings:** one JSON file, `settings.json`, in the system's folder for app data, owned by the
  core. `"modules"` says which modules are on. A module's own values are under its id, such as
  `"sift"`: the core keeps them without knowing what is in them, so a module can add a value
  without the core changing. The panel's theme is under `"theme"`.
- **The settings window** writes that file (built 28 Nov 2026, it was planned after the AI
  module). What it holds and how it looks is in [its own section](#the-settings-window).
- **Action log:** kept by the core and shared by all modules. One text file, `actions.jsonl`, with
  one line per action. Undo moves the file back, and refuses if something is in the way.
- **Where those two files are:** `~/Library/Application Support/net.jerryxf.shelf/` on macOS,
  `%APPDATA%\net.jerryxf.shelf\` on Windows. Sift's list of files put aside is there too.
- **Interface:** one floating panel, where the shelf and Sift each have a view, and the settings
  window. Both are the same web page: it draws one or the other.
- **AI module:** talks to an OpenAI-compatible local server (LM Studio at `http://localhost:1234`).
  Changing the model is a setting.
- **Core logic has no UI code in it,** so the interface can change without rewriting the modules.

### Framework: Tauri 2

- **One codebase for macOS and Windows:** a Rust core and a web interface.
- **No bundled browser.** It uses the system web view (WKWebView on macOS, WebView2 on Windows), so
  the installer stays small.
- **Idle cost is low.** Until a window is first opened only the Rust process runs: tray icon, file
  watching, modules (15 MB measured). Windows are created when shown and destroyed when hidden.
  After the first one, two small helper processes of the web view stay until the app quits (about
  39 MB in all with nothing open, 63 MB with the shelf open).
- **The two web views are different engines,** so the interface is tested on both systems.
- **Tray, menus, notifications and dialogs are the system's own.**

Considered and set aside: Kotlin Multiplatform with Compose (JVM memory use), native Swift plus a
separate Windows app (every interface feature built twice), Wails 3 (not yet stable).

**First prototype:** a tray icon and a floating shelf panel that files can be dragged into and out
of, on both systems. Dragging files out and a panel that does not steal focus both rely on plugins
(`tauri-plugin-drag` and, on macOS only, `tauri-nspanel`), so this is the riskiest part. Native
Swift was the fallback if it did not feel right.

- **Result on macOS (25 Nov 2026): it passes.** Checked by script and tried by hand: dragging in
  and out feels natural, clicking the panel leaves the app in use alone, and the panel looks at
  home. The Swift fallback is not needed.
- **Windows:** it builds on GitHub into an `.exe` and a 1.2 MB installer
  (`.github/workflows/windows.yml`, started by hand), but has never been run there.
- **To run it:** `pnpm install`, then `pnpm tauri dev`.
- **Measurements and limits found:** [docs/prototype-notes.md](docs/prototype-notes.md).
- **What to try on Windows:** [docs/windows-checklist.md](docs/windows-checklist.md).

What follows, in the order agreed on 28 Nov 2026:

1. Try the redesigned Sift tab by hand, and refine it. Done on 28 Nov 2026: see
   [docs/prototype-notes.md](docs/prototype-notes.md).
2. The settings window, from a mock-up. Built on 28 Nov 2026, to be tried by hand. Its folder
   picker uses `rfd`, agreed on 28 Nov 2026. It added 2 packages to the lock file. The Tauri
   dialog plugin would add 3, and `rfd` is one of them.
3. The watcher: Sift notices a file when it arrives. One more library (`notify`), agreed.
4. The notification. One more library.
5. Step 3: the AI module, plugged into Sift.

Testing on Windows, with [the checklist](docs/windows-checklist.md), can be done at any point.

Done since the prototype:

- 26 Nov 2026. What modules need in the core: the list of modules, settings, and the action log
  with undo.
- 26 Nov 2026. Sift's logic: finding the course folders, ordering them for a file, listing the
  files that wait, and filing one.
- 27 Nov 2026. Step 2, first half: Sift is a module, with its settings, its tab in the panel, and
  filing, Undo and Skip by click.
- 28 Nov 2026. Step 2, design round: the Sift view was redesigned after Jerry tried it. Cards,
  Finder's previews, a colour per course, Skip and Hide, the summary of older downloads, themes,
  and looser matching of folder names.
- 28 Nov 2026. Jerry tried the new view by hand. Two small changes: a bigger preview, and Undo
  where Skip was.
- 28 Nov 2026. Sift files into a list of folders, each with keywords if wanted. The school folder
  and its `Session N` rule are gone.
- 28 Nov 2026. The settings window: General, Sift and Storage, opened from the tray menu and
  from a gear in the panel. Sift takes a change with no restart.

What was built and the choices still open are at the end of
[docs/prototype-notes.md](docs/prototype-notes.md).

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

None of these blocks the first version of Sift. The ones that did were settled on 25 Nov 2026 and
are written into the sections above.

- **Which small model** Sift uses by default.
- **Auto-move or ask first,** and the confidence needed for auto-move.
- **How Expedite is included:** bundle the CLI, or write the upload again in Rust.
- **A Trash button on each Sift card.** Wanted, and left for later. The card has room for it,
  next to Show in Finder. It would turn the rule "never deletes" into "never deletes for good",
  and it likely needs a new library.
- **The action log is only cleared by hand.** A move takes about 200 bytes, and Undo needs its
  line. The settings window has the button to clear it (built 28 Nov 2026), which first says that
  past moves can then no longer be undone. Nothing clears it by itself.
- **When a file "arrived".** Today it is when the file was made. An experiment in a side folder
  (`.worktrees/sift-date-added`) uses the date macOS itself keeps. Not decided.
- **Is a module the settings file does not mention on or off?** Today it is on, and Shelf adds
  the missing line to the file at the next start. Proposed: keep it. Sift does nothing, and reads
  nothing, until a folder is on its list. Worth another look now that the settings window shows
  every module with its switch.
- **The smaller choices made for the prototype and for the core pieces,** listed in
  [docs/prototype-notes.md](docs/prototype-notes.md).
