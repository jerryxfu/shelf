# Sift: design notes

What was drawn before Sift's view was built. The decisions themselves are in the
[main README](../../README.md), under Sift. How it is built and tested is in
[prototype-notes.md](../prototype-notes.md).

## The design rounds

Seven clickable mock-ups, in [design-rounds](design-rounds). Each is a single HTML file: open it in a
browser. They are drawings, not code to copy, and every name in them is made up. The comment at the
top of each file says what changed from the round before.

| File          | Date        | What it shows                                                                  |
|---------------|-------------|--------------------------------------------------------------------------------|
| `round1.html` | 26 Nov 2026 | The first view: rows that fold, and older downloads under a fade. Built on 27 Nov |
| `round2.html` | 27 Nov 2026 | Three directions side by side: Quiet, Course colours, Bigger previews           |
| `round3.html` | 27 Nov 2026 | Direction C made compact, the donut summary, themes, the waiting animations     |
| `round4.html` | 27 Nov 2026 | Themes per mode, and two ways to lay out the folder buttons (A and B)           |
| `round5.html` | 27 Nov 2026 | Theme colours adjusted, three panel sizes, a skipped file that stays in sight   |
| `round6.html` | 27 Nov 2026 | Layout B, 320 by 460, Skip then Hide, Hide all with Undo. **This one was built** |
| `round7.html` | 30 Nov 2026 | A folder guessed by a model, its notification, and the AI page of the settings. **Panel 1 was built** |

One thing in round 6 was not built: the countdown on the Undo of a skip (its second panel). Undo
lasts until the panel closes.

Round 7 drew the model's reason in the folder's tooltip (panel 1) or in a line under the folders
(panel 2). Panel 1 was built: the reason is extra, and the card keeps its height. Moving a file
without a click came after the round, so it is not drawn there.
