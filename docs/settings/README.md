# The settings window: design notes

What was drawn before the settings window was built. The decisions themselves are in the
[main README](../../README.md), under "The settings window". How it is built and tested is in
[prototype-notes.md](../prototype-notes.md).

## The design rounds

Three clickable mock-ups, in [design-rounds](design-rounds). Each is a single HTML file: open it in a
browser. They are drawings, not code to copy, and every name in them is made up. The comment at the
top of each file says what changed from the round before.

| File          | Date        | What it shows                                                                    |
|---------------|-------------|----------------------------------------------------------------------------------|
| `round1.html` | 28 Nov 2026 | The window, its three pages, the two ways in, and a folder that is gone            |
| `round2.html` | 28 Nov 2026 | The same, with a handle to drag a folder by. **The window was built from this one** |
| `round3.html` | 8 Dec 2026 | A search bar at the top of the sidebar. **The search was built from this one**      |

Things a mock-up cannot do, and how it stands in for them:

- "Add folder…" picks a made-up folder. The app opens the system's folder picker.
- "Choose…" for the watched folder picks a made-up one too.
- A folder dropped from Finder has no full path in a browser, so its path starts with "…".
- Clear, Restart and Show in Finder change the drawing only.
