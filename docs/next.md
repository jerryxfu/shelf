# Review and what's next

What a read through the whole project gave. It is a list to decide from, not a record: once an item is
decided, it moves to an issue or to the README, and this file goes away.

The state is good. There is no big problem, and no part needs a redesign.

## Looked at, and worth keeping

- **`office.rs`, the button "Add all open in".** The largest part for one button, about 340 lines. Most of it
  is needed: Office gives web addresses for OneDrive files, and there is no shorter way back to a path.
- **The "date added" of a file (`waiting.rs`).** Undo puts it back. Without it, a file put back would count as a
  new download and be announced again.
- **Dragging the folder cards (`SiftSettings.tsx`).** About 100 lines, and the arrows do the same job. This is
  the one to drop if you never drag them.
- **The test aid (`dev.rs`).** About 320 lines, but not in the app people get.

## To decide

**A second copy of Shelf can run.** It is a known limit: two copies could give two moves the same number. It is
most likely on Windows, with a double click. Tauri has a plugin for it (`single-instance`). Suggested: add it
before the first run on Windows.

## Next, in the order I would do it

**1. More guesses, from past moves and with no model.** Your own note: files that start with `Math_` got none.
If several files that start the same way all went to one folder, offer that folder first. It needs no model and
no setup. It would never count as sure at first, so it would not move a file by itself. Say on the card where
the guess comes from, and say why when there is none.

**2. Apple's own model, with maybe no new code** ([issue 1](https://github.com/jerryxfu/shelf/issues/1)). macOS 27
has a command, `fm`. Its manual says `fm serve` starts a local server with the same protocol as LM Studio, with
the list of models too. The issue planned a bridge to Swift, which may not be needed: start `fm serve`, put its
address on the AI page, and try. Not tried here. To find out:

- whether it accepts what Shelf sends: a JSON schema, and the `ttl` that is LM Studio's own,
- whether it keeps the fields in order, which the question relies on,
- how it does on the 45 files, and how often it refuses one,
- whether a friend's Mac can do it: Apple's terms must be accepted once, as an administrator.

The model `pcc` must stay out: it runs on Apple's servers, not on the Mac.

**3. Start with the computer.** Shelf is made to run all day, and there is no setting for it. One switch on the
General page. Apple's call for it is `SMAppService`, so on macOS it likely needs no new library.

**4. Run it on Windows once,** with [the checklist](windows-checklist.md). Everything else for Windows waits
for it.

**5. A disk image and an icon for friends.** Best after 1 and 3. Update the libraries then too: Tauri 2.13 is out.

### Ideas, smaller or further away

- A keyboard shortcut that opens the panel from anywhere.
- A click on the menu bar icon opens the panel, and a right click the menu.
- "Move all" when several new downloads have a sure guess for the same folder.
- A folder of screenshots as a second watched folder.
- Expedite: still the largest of the planned ones, and still waiting on its open decision.
