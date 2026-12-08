# Shelf

A desktop assistant for macOS and Windows, built from modules. It runs in the background, keeps files
where they belong, and gives you a place to hold files before you do something with them. A local AI
model is one of its modules, so nothing you sort ever leaves the machine.

> **Status (1 Dec 2026): on stand-by, and it works on macOS.** A tray icon, a floating panel
> with two tabs (Shelf and Sift), and a settings window. Sift lists the downloads and moves each
> into a folder with one click, with Undo. It notices a file the moment it arrives: the menu bar
> icon gets a dot, and a notification offers to move it when it has a guess. The guess comes from
> the file's name, or from a local model that reads what is written in the file. It is small and
> light: a 3.8 MB app, 16 MB of memory when idle. On Windows it builds but has never been run.
> What is left for later is under [Parked](#parked). How it is built, tested and measured is in
> [docs/prototype-notes.md](docs/prototype-notes.md).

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
| **Sift**     | Moves new downloads into folders, with one click or by itself                | Works on macOS |
| **Shelf**    | Keeps files at hand: a click opens one, a drag takes a copy out. Kept when Shelf quits | Works on macOS |
| **AI**       | Gives the other modules a local model to ask. The model can be swapped        | Works on macOS, with LM Studio |
| **Expedite** | Sends what is on the shelf as an [Expedite](https://jerryxf.net/expedite) drop | Planned, not started |
| **Pin**      | Keeps a chosen window on top of the others. Windows only                      | Planned, not started |

"Works on macOS" means built and checked by script on this Mac. The shelf, the Sift tab and the
settings window were also tried by hand. What the AI module adds to them was checked by script only.
On Windows the app builds and has never been run.

- **Modules are built into the app,** not loaded from outside. Each one lives in its own folder,
  with its name and the systems it supports.
- **Each module can be switched on or off** in the settings. A module that is off starts nothing.
- **A module is hidden on a system it does not support.** macOS gives apps no supported way to keep
  another app's window on top, so Pin is hidden there.
- **AI is optional.** Without a model, Sift still moves a file with one click. The model runs in an
  app of its own, such as LM Studio or Ollama: Shelf does not carry one, which would add
  gigabytes to a 3.8 MB app.

### Sift

How it works:

- **Trigger:** a new file appears in the watched folder. Half-finished downloads are skipped.
- **The name first.** A folder the file's name names is the guess. That is instant and free,
  and such a file never reaches a model.
- **Then the model,** when the name gives no guess and the AI module is on. A file that just
  arrived is asked about at once. Any other, an older download too, when its card comes into
  view. Once per file, and again when the folders or their keywords change.
- **One question at a time.** The files to ask about wait in one line: the cards in view first,
  then the files that just arrived. A card that left the view before its turn leaves the line.
- **Clues:** the file's name, kind and size, the address it was downloaded from, and the first
  3,000 letters of its text.
- **macOS reads the text, with no code for each kind of file:**
  - A PDF and a Word file (`.docx`, `.doc`, `.rtf`, `.odt`) are read exactly.
  - Any other file Finder can preview is read from a picture of its first page: a scanned PDF,
    a screenshot, slides, a spreadsheet. macOS recognises the text in it.
  - On Windows only plain text files are read for now.
- **Decision:** the model gets the clues and the numbered list of folders, with their keywords.
  It answers in four steps: what the file is about, which subject that is, a folder's number
  or 0 for none, and "sure" or "not sure". A number, so it cannot name a folder that is not on
  the list.
- **A folder whose name does not say its subject needs a keyword.** "Mise en forme" is a
  phys-ed course to its student, and formatting to anyone else. With the keyword
  `éducation physique`, the model knows. A keyword added in the settings counts at once: the
  old guess goes from the card, and the model is asked again.
- **Action:** Sift suggests. A switch in the settings, off at first, has it move a file with a
  sure guess by itself. A notification then says where the file went, with Undo.
- **Without a model, Sift reads names only.** It offers every folder, with the ones the file's
  name names first.

Rules Sift follows:

- **Never deletes, never overwrites.** It only moves and renames.
- **Renames only when it clearly helps,** and the original name always stays in the new name.
  Today the one case is "Keep both".
- **Files only into the folders on its list.** The page cannot name any other folder.
- **Handles French and English** file names and contents.

The Sift tab, as built. Its seven mock-ups are in [docs/sift](docs/sift/README.md):

- **Two tabs in the panel's header,** Shelf and Sift, with the number of new files next to Sift.
  The panel is 320 by 460. With one of the two modules off, there are no tabs.
- **One card per file:** its picture as Finder shows it, its name, its kind, size and when it
  arrived. On the right: Skip, and Show in Finder.
- **The folder buttons are under the name,** best guess first. Only the first row shows. A
  button at its end, such as "+2", unfolds the rest.
- **Each folder has a colour,** given by its place in the list. There are eight, then they start
  again. A folder the file names is tinted and ringed in its colour.
- **A folder the model guessed has a sparkle in place of its dot,** and comes first. Sure: tinted
  and ringed, as a named folder. Not sure: not tinted. The model's reason is the button's
  tooltip. While a file waits for the model, a sparkle breathes after the file's time.
- **The folders never change order under the pointer.** An answer that comes while the pointer
  is over the card waits until it leaves.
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
- **For a file of the same name, that line has a "Keep both" button.** The file then goes next
  to the other one with a number in its name, as `lab (1).pdf`. Its line says the new name, and
  Undo gives it its own name back.
- **Files dropped on the panel go on the shelf,** whichever tab shows.

The search, as built. Its drawing is [round2.html](docs/shelf/design-rounds/round2.html):

- **A bar under the header,** on both tabs. One search for both: it stays when the tab changes, and is gone
  when the panel is hidden.
- **A click anywhere in the panel gives it the keyboard.** From then on a letter typed goes into the bar,
  clicked or not. Escape, or the X in the bar, empties it. A group's name field keeps its own letters.
- **Only file names are searched.** Case and accents do not count: `resume` finds `Résumé`.
- **Several words:** a file must have all of them, anywhere, in any order. Each word has a colour, blue, purple,
  orange, then blue again, and the part of a name that matches is marked in it.
- **What does not match is hidden.** With nothing left: "No match on this tab.", and how many match on the
  other tab.
- **The number next to each tab is then its number of matches,** in grey on both.
- **On the Sift tab every file is searched:** the new files, the older downloads and the hidden ones, in one
  list, under "Older downloads · 2" and "Hidden · 1". The summary and its sheet are away while the search
  lasts. After, the sheet is up or down as it was.
- **The bar has a thin grey ring while the caret is in it,** and none otherwise.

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

- **Only when Sift has a guess:** the file's name names exactly one folder. With two named, the
  one named whole, or by a keyword, is the guess. Failing that, a folder the model is sure of.
  A file with no guess, or one the model is not sure of, gets the dot alone.
- **It says** the file's name and "New in Downloads. Looks like Physique." For a model's guess:
  "Looks like Physique: kinematics is a physics topic." It makes no sound.
- **Its button, "Move to Physique", files the file.** The button shows when the pointer is over
  the notification. Then a second one says "Moved to Physique", with an Undo button. The next
  time the panel opens, the file has its line there too, with Undo, as if the panel had filed it.
- **A click on the notification itself opens the panel on the Sift tab.** macOS brings Shelf to
  the front for such a click. A click on a button does not.
- **A burst of files is one notification,** and only if one of them has a guess. With several,
  it is a summary with no button: "3 new files in Downloads. 2 look like Physique, 1 looks like
  Chimie." The model's guesses come a moment later, in a notification of their own.
- **Set to move files by itself,** Sift files a new file that has a guess, and the notification
  says "Moved to Physique", with Undo. Several at once are a summary: "Moved 3 files. 2 to
  Physique, 1 to Chimie." Never while the panel is open, and never when macOS does not let
  Shelf post: a move nobody is told about would be a file that vanished.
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

How a folder's name is found in a file's name. Case and accents never count, and a capital inside a
word starts a new word (`PhysiqueLabo3.pdf`). There is no list of special cases, and nothing is
about one language:

- **Whole,** word for word: `Physique - labo 3.pdf` names Physique.
- **A word can stand for the name.** There are two signs:
  - **The same start:** the same first 4 letters, as `physics` and Physique.
  - **Letters in order:** 3 letters or more, all in the name, in order, from the same first
    letter, as `phy`.
- **With both signs the file names the folder:** `phys_labo3.pdf`, `physq notes.pdf`.
- **With one sign the folder only moves to the front.** `physics notes.pdf` does not name
  Physique: letters cannot tell it from `chimney.pdf` and Chimie.
- **One slip still names the folder,** when its name has 6 letters or more: a letter missing, one
  too many, a wrong one, or two swapped. `phsyique labo.pdf` and `Physiques.pdf` name Physique.
  The first letter must be right.
- **A name of 4 letters or fewer,** such as TOK, is only named whole: no shorter word can show
  both signs. `tokyo.pdf` does not name it.
- **A name of several words** must be there whole, in order.
- **A keyword,** when the folder has some: found whole, it names the folder as the folder's own
  name would. Never in a looser way: with the keyword `stage`, `backstage.pdf` names nothing. A
  keyword is the way to say what letters cannot, such as `physics` for Physique.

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
- **Four pages in a sidebar:** General, Sift, AI, Storage. A later module gets a page of its own.
- **No Save button.** A change is kept at once, and Sift takes it with no restart.
- **A search bar at the top of the sidebar,** with the panel's matching, colours and grey ring. The drawing:
  [round3.html](docs/settings/design-rounds/round3.html).
  - Searched: a line's words, the small words under them, and the title of its section. A title that matches
    brings all its lines. On the Sift page, also each folder's name, the folders found inside it, and the
    keywords. Not what is typed in a field or chosen: a path, the server's address, a theme's name.
  - The pages keep their layout. A line with no match is dimmed. Only a line that matches has marks.
  - A keyword that matched and is not in sight shows at the bottom of its folder's card, as "Physique: labo".
  - In the sidebar a page says how many of its lines match, as "(2)". One with none is dimmed, and can still be
    clicked. With no match on any page: "No match in the settings."
  - The window goes to the first page with a match when the page that shows has none, and brings the first
    match into sight. Once a page is clicked, it stays until the next letter.
  - Letters only go into the bar when the caret is in it: the pages have fields of their own. Escape, or the X,
    empties it. The search is gone when the window closes.
  - What is said in orange is never dimmed.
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
  - **Notifications:** one switch, "Notify me when a download has a guess". On by default. If
    macOS does not let Shelf send them, the page says so in orange. Under it, "Move the
    download when the guess is sure". Off by default.
  - **How long a hidden file stays hidden:** 1 month, 3 months, 6 months or never.
- **AI:**
  - **The server's address,** `http://localhost:1234` unless another is typed. Under it, in
    green or in orange, whether it answers. Only plain `http://`: nothing leaves the machine.
  - **The model,** from the list the server gives. "Automatic" is the model that is loaded, or
    else the first on the list.
  - **A switch for Sift,** and a "Try" button that asks about a made-up file and says the
    answer and the time it took.
  - **How often the model was right,** under the switch: "The model was right 12 times out of
    15." Counted from the action log, so it starts again when the log is cleared.
  - **No server is not a problem to look at:** the page says it, and there is no orange dot.
- **Storage:** each of Shelf's own files with its size. The action log and the list of files put
  aside have a Clear button, which first says in red what clearing does. The settings have a
  Reset button: Shelf starts again with empty settings, and the file as it was is kept as
  `settings-old.json`.
- **Something to look at is said in orange,** and only here, never in the panel:
  - A folder that is not there, on its card. The same for the watched folder.
  - The action log or the list of files put aside, once it passes 1 MB, on its line in Storage.
  - The page's name in the sidebar and the gear in the panel get an orange dot.
  - Settings that cannot be read take the place of the page's controls, with a button that
    shows the file and one that resets the settings. Nothing is written until the file is fixed
    or the settings are reset.
- **Every page reads its part again when the window comes to the front,** so a folder removed
  in Finder, or a file fixed by hand, shows without closing the window.

The settings file, for the day it has to be read or fixed by hand:

```json
"modules": { "ai": true, "shelf": true, "sift": true },
"ai": { "model": "", "server": "http://localhost:1234", "sift": true },
"sift": {
  "auto_move": false,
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
- `auto_move`: whether a new file with a sure guess is moved without a click. Only with `notify`.
- `ai`: the server's address, the model's name (empty means Automatic), and whether Sift asks.
- A key a module does not know is said as an error, so that a slip in a name is not ignored.

### Shelf and Expedite

- The shelf is a place to drop files from anywhere and pick them up later.
- A row is a file as Sift draws it: its picture, its name, its kind and size. A click opens the file. A drag
  takes a copy out. The X takes the row off, and the file stays where it is.
- The rows are kept when Shelf quits. A row whose file is gone stays, and says "Could not find" in orange
  until the file is back.
- Rows can sit under a name: a group. The rows with no group are at the top. With none, a slim strip says
  "Drop files here (ungrouped)". A file is on the shelf once, in one place.
- A file dropped on a group's card goes to the end of that group, folded or not. One that is on the shelf
  already moves there. Dropped anywhere else on the panel it gets no group, and one that is in a group stays.
- While files are held over the panel, the card under them is outlined. Anywhere else, an outline goes around
  the list and the place they would land at lights up in it: the rows with no group, or the slim strip. With
  the list scrolled, that strip is pinned to the top of the list. Nothing moves when files come over the panel.
- "Keep these 3 as a group…", under the rows with no group, turns into a field for the name. Enter, the check
  and a click elsewhere keep it. Escape and the X drop it. The new group goes first.
- A group is a card: an arrow that folds it, its name, how many rows it has, "Open all", and a menu with Rename
  and "Remove the group". The fold is kept too. A group with no row stays.
- "Remove the group" takes the group and its rows off the shelf. The files stay where they are. A line at the
  bottom says so, with Undo, until the panel closes.
- A row has a menu, left of its X: Open, Show in Finder, and "Move to" with the other groups, "No group" and
  "New group…". A moved row goes to the end of where it goes.
- The number next to "Shelf" counts only the rows with no group.
- During a search a group shows only its rows that match, as "1 of 3", unfolded whatever its fold. A group with
  none is hidden. "Keep these as a group…" and "Open all" are hidden too, and the arrow folds nothing. All of it
  is as it was once the bar is empty. The button at the bottom stays.
- While PowerPoint, Word or Excel is the app in front, a button at the bottom says "Add all open in
  PowerPoint". A click asks that app which files are open, and puts them on the shelf with no group, at the
  end. One that is on the shelf already stays where it is. macOS only.
  - The app is asked at the click, never before. The first time, macOS asks whether Shelf may control that app.
    After a no: "Shelf does not have permission to ask PowerPoint." macOS does not ask twice: the switch is in
    System Settings, Privacy & Security, Automation.
  - A file in OneDrive is answered as a web address. Shelf looks for its path in each OneDrive folder of the
    Mac (`~/Library/CloudStorage`). A file that is not there: "Could not find" and its name, and nothing is
    added for it. A file never saved is left out.
  - With nothing new: "Already on the shelf." With no saved file open: "Nothing to add from PowerPoint."
- Expedite is the first action on shelved files: drop files, click send, get a code and a link.
- The [Expedite CLI](https://github.com/jerryxfu/expedite-cli) already does the upload and prints the
  drop's code on standard output, so the module can call it or use the same API.

### Ideas for later

- **Decks** (Jerry, 4 Dec 2026): keep the files you would otherwise leave open, and open them again from
  Shelf. The case: three PowerPoints for a class, not needed now, kept open only because finding them
  again is slow. It is drawn: [docs/shelf](docs/shelf/README.md). Built, and tried by hand on
  macOS: the rows are kept, a click opens a file, a row has its picture, a row whose file is gone
  stays, the groups, the drop on a group, and the button, with PowerPoint, Word and Excel and files in
  both kinds of OneDrive.
  - **Decided: the shelf grows up, with no new module.**
    - The interface says "group", not "deck": a PowerPoint file is also called a deck. Decks
      stays the name of the idea.
    - Every row is kept when Shelf quits.
    - Rows can sit under a name, in the Shelf tab: that is a group. Rows with no group are the plain
      shelf, at the top. Files always land there.
    - "Keep these 3 as a group…", under the rows with no group, gives them a name. The new group
      goes first.
    - A group is a card that folds, with "Open all" and a menu: Rename, and Remove the group. Remove
      takes its rows off the shelf, with Undo. The files stay where they are.
    - The number next to "Shelf" counts only the rows with no group.
    - A file dropped on a group's card lands in that group. Dropped anywhere else, it lands with
      no group. With groups and no row outside them, a slim strip at the top says "Drop files here
      (ungrouped)". While a file is held over a list that is scrolled down, the same strip is
      pinned at the top, one row high.
  - **Decided: a row.**
    - A click opens the file. A drag takes a copy out, as now.
    - It is drawn as a file is in Sift: its picture as Finder shows it, its name, and under it
      its kind and size. 43 high.
    - It has a menu (Open, Show in Finder, the groups to move it to) and, at its right end, the
      X that takes it off.
    - A row whose file is gone stays, and says "Could not find" in orange.
  - **Decided: the shelf holds files only,** never links.
  - **How a file gets there.** Tried by hand, with the shelf as it is:
    - **A drop from Finder** works.
    - **The small icon in a window's title bar** drops on the shelf from Preview, for a file on
      the Mac and for one in OneDrive. From PowerPoint and Word, only for a file on the Mac. For
      one in OneDrive the icon shows and dims under a click, but cannot be dragged at all.
    - **Asking PowerPoint which files are open works,** with one line of AppleScript and no new
      library. macOS asks once, per app, whether to allow it. For a file in OneDrive the answer
      is a web address, not a path. Its end is the path inside the OneDrive folder on the Mac:
      - Personal: `https://d.docs.live.net/<account>/<path>`.
      - School or work: `https://<school>-my.sharepoint.com/personal/<user>/Documents/<path>`.
    - **Decided: one button adds every file open in the Office app in front,** and says so: "Add
      all open in PowerPoint". It shows only when such an app is in front. A file that is on the
      shelf already is not added twice. Shelf asks the app only at the click. A count on the
      button was dropped: it needs the answer before the click, each time the panel opens.
    - Shelf looks for the path in each OneDrive folder on the Mac. If the file is not there, it
      says "Could not find" with the file's name, and adds nothing. If macOS said no: "Shelf
      does not have permission to ask PowerPoint."
  - **Still open:**
    - **A file that was moved or renamed since.** macOS can follow one. Windows cannot.
    - **Windows.** Not looked at.
    - **Not drawn:** the drop onto a group, and changing the order of rows and groups. The order
      is not planned.
    - **A fault seen on the way:** after a drag from PowerPoint's title bar, with the panel over
      the slide, the pointer leaving the panel selects as if the button were still held. Not
      looked into.
- **A search in the panel** (Jerry, 8 Dec 2026). Built, and tried by hand on macOS. The drawing:
  [round2.html](docs/shelf/design-rounds/round2.html).
  - A bar under the tabs, the panel's full width, on both tabs. One search for both: it stays when
    the tab changes.
  - A click anywhere in the panel gives it the keyboard. From then on, typing goes into the bar,
    clicked or not. Escape, or the X in the bar, empties it.
  - Only file names are searched. Case and accents do not count.
  - Several words: a file must have all of them, in any order. Each word has a colour of its own,
    and the part of a name that matches is marked in it.
  - What does not match is hidden. A group shows only its matching rows, as "1 of 3", and unfolds
    while the search lasts. "Keep these as a group…" and "Open all" are hidden then.
  - The number next to each tab is then its number of matches.
  - The bar has no ring while the panel merely has the keyboard. With the caret in it, a thin
    grey one, never the accent.
  - Left out: filters, and a second bar.
  - To check when built: on Windows the panel never takes the keyboard today.
- **A search in the settings window** (Jerry, 8 Dec 2026), so that both windows behave alike. Built,
  and tried by hand on macOS. The drawing: [round3.html](docs/settings/design-rounds/round3.html).
  - A bar at the top of the sidebar, with the panel's matching, colours and grey ring.
  - Searched: a line's words, the title of its section, and on the Sift page the folders' names
    and keywords.
  - A line with no match is dimmed and keeps its place. Only a line that matches has marks.
  - In the sidebar a page says how many of its lines match, as "(2)". One with none is dimmed.
  - The window goes to the first page with a match when the page that shows has none.
  - Letters only go into the bar when the caret is in it: the pages have fields of their own.
- **Better guesses for Sift, with no bigger model** (Jerry, 8 Dec 2026). Three ideas, nothing built or
  tested. The reason: too many files get no guess.
  - **1. Learned keywords.** A click on a folder is a free label. Sift suggests a keyword for that
    folder from the file's name, in the settings, to accept or drop. Never added silently: a keyword
    counts as much as the folder's name, and a bad one ("devoir", "scan") makes a wrong guess that
    looks sure. Suggested only when the word is in several files moved there and in none moved
    elsewhere. Cheap, and it helps with no model. The gain is likely modest: names say little.
  - **2. Past examples in the question.** The 3 or 4 past moves most like the new file are added to
    what the model reads. Needs one more line kept per move: what the file was about, which the
    model already writes. The risk: a small model copies its examples. Two fixed examples did not
    help it before, so this must pass the 45-file trial.
  - **3. Folders described by what is in them.** A small embedding model gives each file a
    fingerprint, a folder's comes from its files, fingerprints pick the closest few folders, and
    the small model chooses among those. The only idea that helps when names and keywords say
    nothing. The costs: a second model, which must stay optional, a first read of each folder,
    fingerprints to keep fresh, and files that are only in the cloud, which must be skipped or
    reading them downloads them.
  - **The test to run first,** as a script outside the app: for each file already in a course
    folder, set it aside, build the folders' fingerprints from the others, and see how often its
    real folder is first, and in the top three. The same with the folders of its five closest
    files, which says something about idea 2. Jerry allowed it on the real course folders: the
    text goes to LM Studio on this Mac only, and a file that is not downloaded is skipped.
  - **Suggested order:** the test, then 2, then 1, then 3 in full only if the test shows a clear
    gain over 2.
  - **Open:**
    - Which embedding model. It must handle French. To check, with sizes and speed to measure:
      EmbeddingGemma, multilingual-e5-small, bge-m3, nomic-embed-text. Start with one that is
      already in LM Studio, which serves them at `/v1/embeddings`.
    - For 2: how the similar moves are picked, by fingerprint or by name.
    - For 1: how many files make a word worth suggesting.
    - For 3: where the fingerprints are kept, and when a folder is read again.
    - Whether "5 among 50" matters yet: with about ten folders the small model chooses well.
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
  is there too, and so are the shelf's rows and groups, `shelf.json`.
- **Interface:** one floating panel, where the shelf and Sift each have a view, and the settings
  window. Both are the same web page: it draws one or the other.
- **AI module:** talks to an OpenAI-compatible local server (LM Studio at `http://localhost:1234`),
  with Rust's standard library alone: no new library. Changing the model is a setting. What a
  module asks is the module's own: the AI module only carries the question and the answer.
- **Core logic has no UI code in it,** so the interface can change without rewriting the modules.

### Framework: Tauri 2

- **One codebase for macOS and Windows:** a Rust core and a web interface.
- **No bundled browser.** It uses the system web view (WKWebView on macOS, WebView2 on Windows), so
  the installer stays small.
- **Idle cost is low.** Until a window is first opened only the Rust process runs (16 MB).
  Windows are created when shown and destroyed when hidden. After the first one, two small helper
  processes of the web view stay until the app quits (43 MB in all with nothing open). On macOS,
  once the settings window was used with the panel open, the panel is hidden and not destroyed.
- **The two web views are different engines,** so the interface is tested on both systems.
- **Tray, menus, notifications and dialogs are the system's own.**

Considered and set aside: Kotlin Multiplatform with Compose (JVM memory use), native Swift plus a
separate Windows app (every interface feature built twice), Wails 3 (not yet stable).

The riskiest part was a floating panel that does not steal focus and that files can be dragged
into and out of. Both rely on plugins (`tauri-plugin-drag` and, on macOS only, `tauri-nspanel`).
It passed on macOS on 25 Nov 2026, by script and by hand, so the Swift fallback is not needed.

- **To run it:** `pnpm install`, then `pnpm tauri dev`.
- **For friends, on macOS:** `pnpm release:mac` makes a disk image that opens with no warning: signed with
  a Developer ID certificate and notarized by Apple. Apple Silicon only. The plain build needs no certificate.
  How it is set up: [docs/prototype-notes.md](docs/prototype-notes.md).
- **Windows:** it builds on GitHub into an `.exe` and a 1.2 MB installer
  (`.github/workflows/windows.yml`, started by hand). It is not signed: Windows warns once, and two clicks
  get past it. What to try there:
  [docs/windows-checklist.md](docs/windows-checklist.md).

### Model notes

Tested on a MacBook Pro M5 Pro with 64 GB, in LM Studio:

- **The everyday model for Sift is Gemma 4 E4B** (`google/gemma-4-e4b` in LM Studio, MLX 4-bit),
  chosen on 1 Dec 2026. It takes 6.86 GB on disk and in memory, loads in 7 seconds, and answers
  in half a second. It handles French. Qwen 3.5 4B was the other candidate, and was not tried.
- Cap the reply length and ask for structured (JSON) output. Qwen3.8 27B spent 20 minutes "thinking"
  on one question without answering until a token cap was added.
- **Turn thinking off for Sift.** It made a 3-second answer take a minute or more. LM Studio's chat
  API has no thinking switch for the Qwen models tested. What worked first: the raw `/v1/completions`
  endpoint with a hand-written prompt that ends in an empty `<think></think>` block. That prompt
  only suits Qwen.
- **What Shelf uses:** the chat endpoint, `/v1/chat/completions`, with the shape of the answer as a
  JSON schema. The answer has to be the JSON from its first letter, which leaves no room to think.
  It works with any model and any server that speaks this protocol. On LM Studio 0.4.28, Gemma 4
  26B answers in 0.7 s and Qwen3.6 35B in under 2 s. Gemma 4 E4B thinks too when left to, and
  the schema stops it as well. LM Studio puts a thinking model's answer under
  `reasoning_content`: Shelf reads it there.
- **The question is worded for the small model,** so that Sift works for a friend with a light
  model. Gemma 4 E4B follows it to the letter. Told only that "sure" means the clues plainly
  point to a folder, it said "not sure" to almost everything: it needs an example of what sure is,
  and "most files belong in no folder".
- **The small model is led in steps.** Left to pick a folder at once, it goes by a word the file
  and a folder share: a phys-ed course plan, full of "physique", went to Physique. Made to write
  the file's subject first, in English, it picks by the subject. On 45 made-up files (14 names,
  13 with text, 18 with a word that means two things) it went from 39 right, 2 of the misses
  wrong and sure, to 43 right and none wrong and sure.
- **What did not help the small model:** a rule about shared words with no subject step, two
  worked examples, and a second question that checks the folder picked. That last one refused
  a physics worksheet for Physique.
- **Text from inside the file is what the model needs.** With names alone, 17 of 20 real files
  got "no folder".
- **More text costs no time.** Gemma 4 E4B answers in 0.6 to 0.7 s with no text and with 6,000
  letters alike.
- **The picture of a page, sent to the model, was tried and dropped.** All three models take
  pictures, and the answer comes as fast. But the model shrinks the picture: on 2 of 3 dense
  pages it missed the small print, picked a wrong folder and was sure. Text recognition by
  macOS read the same pages without a slip.
- **LM Studio runs 4 questions at once.** 6 files with text took 4.0 s one after the other and
  2.2 s all at once, each answer then taking 1.2 to 2.2 s. Sift asks one at a time: the card in
  view gets its answer first, in 0.7 s.
- **What did not switch Qwen's thinking off** on that endpoint: `reasoning_effort`,
  `enable_thinking`, `/no_think`. LM Studio's own `/api/v1/chat` refuses `"reasoning": "off"` for
  both models.
- **A model is only in memory around the time it is asked.** LM Studio loads it at the first
  question (half a minute for a large one) and unloads it 5 minutes after the last: Shelf asks for
  that with `ttl`. With nothing loaded, a question that names no model is refused. Shelf then asks
  the first model on the list by name.
- Qwen3.6-35B-A3B runs at about 64 tokens per second, Qwen3.8 27B at about 9.5, with similar answers
  on the tasks tried. Both were set aside for Gemma 4 E4B, so that Sift is tuned for a light Mac.

## Parked

Left for later on 1 Dec 2026, when the project went on stand-by. Nothing in the code is half built.

- **More guesses.** From using it (Jerry, 6 Dec 2026): too many files get no guess, which is not
  satisfying. A run of files that start with `Math_` got none. Seen that day: the list had no folder for
  them, and the model server was not running, so only names were read.
  Ways to look at: guess from earlier moves in the action log (the files that started with `Math_`
  went to this folder), start or find the model server without the person, and say on the card
  why there is no guess.
- **Run it on Windows once.** It builds and passes the linter, and has never been started. What to
  try: [docs/windows-checklist.md](docs/windows-checklist.md). After that, the notification there,
  and the text of a PDF and of a Word file.
- **Sift on Desktop screenshots.** Today it watches one folder: Downloads, unless another is set.
- **Tell a sure guess from one that is not, in the count.** The log does not say which it was.
  Worth having before auto-move is on by default.
- **Ask again when the model or the server changes.** Today only a change of the folders or of
  their keywords asks again.
- **A new folder to move into shows at once.** Today it shows at the next look.
- **The Expedite and Pin modules.** Planned, not started.
- **An app icon of its own.** The icons are placeholders.
- **A new disk image for friends.** The one made on the morning of 1 Dec has none of what came after: the line of
  questions, the text read inside files, and the count. `pnpm release:mac`, by hand.
- **The known limits,** each small, are in [docs/prototype-notes.md](docs/prototype-notes.md).

## Open decisions

None of these stops Shelf from working as it is.

- **Should auto-move be on by default?** Today it is a switch, off. The action log keeps what
  the model said next to what was chosen, and the AI page counts its hits and misses from it.
- **How Expedite is included:** bundle the CLI, or write the upload again in Rust.
- **A Trash button on each Sift card.** Wanted, and left for later. The card has room for it,
  next to Show in Finder. It would turn the rule "never deletes" into "never deletes for good",
  and it likely needs a new library.
- **The action log is only cleared by hand,** in the settings window. A move takes about
  200 bytes, and Undo needs its line. Nothing clears it by itself.
- **Is a module the settings file does not mention on or off?** Today it is on, and Shelf adds
  the missing line to the file at the next start. Proposed: keep it.
- **The smaller choices,** listed in [docs/prototype-notes.md](docs/prototype-notes.md).
