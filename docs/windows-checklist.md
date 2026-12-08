# Windows checklist

What to try on a Windows machine. Shelf builds for Windows, but nobody has run it there yet. About twenty
minutes. Tick what works, and write a few words next to anything that does not or looks odd.

## Get the build

1. On the Windows machine, sign in to GitHub and open the repository's **Actions** tab, then **windows build**.
2. Click **Run workflow** to build what is in the repository today. It takes about 7 minutes. The older
   downloads there are the prototype alone.
3. Open the run and download **shelf-windows** at the bottom, under Artifacts. A download is kept for 14 days.
4. Unzip it. There are two files: `shelf.exe` runs the app directly, `Shelf_0.1.0_x64-setup.exe` installs it.
5. Windows shows a blue "Windows protected your PC" box, because the app is not signed. Click **More info**, then
   **Run anyway**.

## What to tell a friend

Shelf has no Windows certificate, and will not get one. So Windows stops the installer once, with a blue box
that says "Windows protected your PC". Two clicks get past it:

1. **More info**, the small link under the text.
2. **Run anyway**, the button that then appears.

The browser may also say the file is not commonly downloaded. Choose **Keep**.

## Starting

- [ ] `shelf.exe` starts with no error box and no black console window.
- [ ] No window opens and nothing appears in the taskbar. Shelf is only an icon in the tray, bottom right. It may
      be hidden under the `^` arrow.

## Tray icon

- [ ] The icon is there. It is the placeholder app icon, not the shelf drawing used on macOS.
- [ ] Left click opens a menu with Show Shelf, Settings… and Quit Shelf.
- [ ] Right click opens the same menu.
- [ ] With Sift on, put a new file in Downloads: the icon gets a blue dot in its top right corner. Move it or
      skip it: the dot goes.
- [ ] Note which click feels right. On Windows, a left click usually opens the app and a right click the menu.

## The panel

- [ ] Show Shelf opens the panel just above the tray icon, whole on screen: not under the taskbar, not cut off.
      If the icon was under the `^` arrow, note where the panel opens.
- [ ] The panel is not in the taskbar and not in Alt+Tab.
- [ ] It stays above other windows.
- [ ] The menu now says Hide Shelf. After hiding, it says Show Shelf again.

## Focus

- [ ] Type in Notepad, then click inside the panel. Notepad stays the active window and keeps its typing cursor.

## Dragging files in

- [ ] Drag a file from Explorer onto the panel: a blue outline, then the file is listed with its name, and under
      it its kind and size. Its picture is a plain drawn icon: Windows has none yet.
- [ ] A folder is listed as "Folder".
- [ ] The same file dropped twice is listed once.
- [ ] A name with an accent (`été.txt`) shows correctly.

## Dragging files out

- [ ] Drag a row into an Explorer folder: a copy arrives and the original stays where it was.
- [ ] Drag a row into another app: an email, a browser's upload box.
- [ ] It starts at once and feels natural. Note what the picture under the pointer looks like.
- [ ] Press, flick and release very fast a few times: nothing stays stuck to the pointer.

## Rows

- [ ] Rows and X buttons highlight under the pointer.
- [ ] The X on a row removes it from the shelf. The file itself is still on disk.
- [ ] A click on a row opens the file in its default app. A drag does not open it.
- [ ] Rename a file in Explorer, then move the pointer over the panel: its row is dimmed and says "Could not find".
- [ ] Quit Shelf and start it again: the rows are still there, in the same order.

## Groups

- [ ] "Keep these 2 as a group…" under the rows turns into a field. **Typing in it may fail on Windows,** where
      the panel never takes the focus: note what happens.
- [ ] With a name kept, the rows are in a card, and a strip above it says "Drop files here (ungrouped)".
- [ ] The arrow folds the card. Hide and show the panel, then quit and start Shelf: the group is as it was.
- [ ] The three dots on a row open a menu inside the panel: Open, Show in Explorer, and "Move to".
- [ ] The menu of a row near the bottom opens over its button, not under. A click elsewhere and Escape close it.
- [ ] "Open all" opens each file of the group in its app.
- [ ] "Remove the group", in the group's menu, then Undo in the line at the bottom: the group is back.
- [ ] Hold a file over a group's card: the card is outlined. Dropped there, the file is at the end of that
      group. Held anywhere else, an outline goes around the list, clear of the scroll bar, and the rows with
      no group light up in it, or the strip. With the list scrolled, a strip is pinned to its top. **On a screen scaled to 125 % or 150 %, note whether the
      right card is outlined:** the place of the pointer is worked out from reading, never run.
- [ ] Dropped on the header or on the strip, the file gets no group.
- [ ] With PowerPoint, Word or Excel in front, the Shelf tab has no button at its bottom: "Add all open in" is
      macOS only.

## The search

- [ ] A bar with a magnifier is under the header, on both tabs.
- [ ] Click the bar and type. **Typing may fail on Windows,** where the panel never takes the focus: note what
      happens, and whether a letter typed after a click on a row goes into the bar.
- [ ] If typing works: only the files whose name has every word show, the matching parts are marked, and the
      numbers next to the tabs are the matches. Escape and the X in the bar empty it.

## Moving and hiding

- [ ] The panel can be dragged by its header, by the space next to the two tabs. **This is the one most likely
      to fail on Windows:** note what happens.
- [ ] The X at the top right hides the panel. Show Shelf brings it back with the files still listed.

## Look

Expected on Windows for now: square corners and a plain background, with no blur behind. That part is macOS only.

- [ ] Text is sharp and nothing is cut off or misaligned.
- [ ] Same on a screen scaled to 125 % or 150 %.
- [ ] It is readable in light and in dark mode (Settings, Personalisation, Colours).
- [ ] Note whether the panel has a border or a shadow, and whether it flashes white when it opens.

## Installer

- [ ] The setup `.exe` installs Shelf, it appears in the Start menu, and it starts from there.
- [ ] It uninstalls from Settings, Apps.

## The settings file

- [ ] After the first start, `settings.json` exists in `%APPDATA%\net.jerryxf.shelf\`.

## Sift

- [ ] The panel's header has two tabs, Shelf and Sift, and a click changes what shows.
- [ ] The Sift tab says "Sift has no folder to move files into." Its button, Open Settings, opens the settings
      window.
- [ ] Add a folder that holds folders: in the settings window, Sift, Add folder…, then "Folders inside" on its
      card.
- [ ] The Sift tab lists what is in Downloads: new files as cards at the top, and a summary of the older downloads
      at the bottom, with a donut. Each card has a plain drawn icon: Finder's previews are macOS only for now.
- [ ] A click on a folder moves the file there. Undo brings it back. The magnifying glass next to Undo opens
      Explorer with the file selected in the folder it went to.
- [ ] The magnifying glass on a card opens Explorer with the file selected. Try a name with a space and one with
      an accent.
- [ ] Skip turns a card into a line with Undo and Hide. Hide puts the file under "Hidden" in the older downloads.
- [ ] The summary slides the older downloads up, and the arrow takes them down again.
- [ ] If OneDrive is on another drive than Downloads, a click on a folder says so and moves nothing. Note it.

## The settings window

It has never run on Windows.

- [ ] "Settings…" in the tray menu is between the panel's entry and Quit Shelf. Note what it shows as a shortcut.
- [ ] It opens a window with the normal Windows title bar, called "Shelf Settings". Note if the app freezes
      when it opens: making a window is the part most likely to go wrong on Windows.
- [ ] The window is in the taskbar, cannot be resized or maximised, and closes with its X. Shelf keeps running.
- [ ] "Settings…" a second time brings the same window to the front. It does not open a second one.
- [ ] The gear in the panel's header opens it too.
- [ ] The sidebar has a search bar, then General, Sift, AI and Storage, with no empty band above the bar.
- [ ] Click the bar and type "mo": each page says how many lines match, the lines with no match are dimmed, and
      "Mo" is marked. Type "zzz": "No match in the settings." Escape empties the bar.
- [ ] General: the three switches, and the themes as pictures. The label says "When Windows is in light mode".
      A click on a theme changes the window at once, and the panel if it is open: a soft gradient, to its
      square corners.
- [ ] Switch a module off: a line and a Restart Shelf button show. The button quits Shelf and starts it again.
      With the shelf off, the tray menu has no Show Shelf. Switch it back on after.
- [ ] Sift, Add folder…: the Windows folder picker opens. Pick a folder: it is a card. In `settings.json` its
      path starts with `~` when it is in your user folder. Note how the path reads on the card.
- [ ] Drag a folder from Explorer onto the list: the list gets a blue outline, then the folder is a card.
      **Note where the outline shows compared to the pointer,** on a screen scaled to 125 % or 150 % too.
- [ ] Drag a folder onto the watched folder: it becomes the watched folder.
- [ ] Type a name and a keyword on a card. Ctrl+V pastes into the field. The X in the keyword field ends it.
- [ ] Drag a card by the handle under its icon: it follows the pointer. Use the arrows too.
- [ ] With the panel open on Sift, a change to the list shows in the panel at once.
- [ ] Remove a listed folder in Explorer, then click back on the window: its card turns orange, and "Sift" in
      the sidebar and the gear in the panel get an orange dot.
- [ ] Storage: the three files with their sizes, and the folder's path under them. Clear… shows its warning in
      red. Show in Explorer opens the folder with `settings.json` selected.

## AI

It has never run on Windows. Nothing is expected to post a notification there yet: only the dot on the icon.

- [ ] With no model server running, the AI page says "No answer at this address." in orange, and Sift works as
      before: a click on a folder moves the file.
- [ ] With LM Studio and its server started: the page says "Answers" in green and lists the models. Try gives an
      answer and a time.
- [ ] Put a plain text file in Downloads whose name says nothing, such as course notes saved as `notes.txt`.
      On its card a small sparkle shows after the time, then one folder comes first with a sparkle.
- [ ] A PDF or a Word file gets a guess from its name and its download address only. Nothing is read inside
      them on Windows yet.
- [ ] Move a file into the folder the model guessed, then look at the AI page: "The model was right 1 time out
      of 1."

## Numbers

From Task Manager. In the Processes tab, open the Shelf group to see its WebView2 processes and use the group's
total.

| State                         | Memory |
|-------------------------------|--------|
| Started, panel never opened   |        |
| Panel open with a few files   |        |
| Panel hidden again            |        |

For comparison, macOS: 16 MB, 74 MB and 43 MB.

## Quitting

- [ ] Quit Shelf removes the tray icon, and no `shelf.exe` is left in Task Manager.
