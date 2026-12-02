# Test aids

Small scripts for checking Shelf without a mouse or a screen. How they fit together is in
[docs/prototype-notes.md](../../docs/prototype-notes.md), under "How it is tested without a mouse". Every
name in them is made up. None is part of the app.

- `drive-app.sh`: drives a test build on scratch folders. Build with `cargo build --features dev-control`,
  copy `target/debug/shelf` to a scratch folder as `shelf-dev`, and check the copy:
  `grep -a -c SHELF_DATA_DIR shelf-dev` must say 1. Then `S=<that folder>; . drive-app.sh; start run1`.
  `start` makes `$S/run1/data`: put the scratch `settings.json` there first. `say <command>` gives the test
  aid a command, `val "$CARDS"` reads the Sift cards (`~` a sparkle, `*` tinted, `(asking)` the sparkle that
  breathes), `sval` is the same for the settings window, `stop` quits.
- `proxy.py <log file>`: stands on port 1299 between Shelf and LM Studio, and writes down each question and
  answer. Name `http://localhost:1299` as `"server"` under `"ai"` in the scratch settings.
- `stub.js`: stands in for the core, to picture the built page in headless Chrome. Build the page with
  `pnpm exec vite build --outDir <scratch>/dist`, copy `stub.js` there, put `<script src="/stub.js"></script>`
  before the page's own script in `index.html`, and serve the folder on localhost. `?w=shelf` is the panel,
  `?page=ai` the AI page, `&down=1` a server that does not answer, `&dark=1` dark mode.
- `windres-standin.sh`: lets the Windows linter run on a Mac. Give its full path in
  `RC_x86_64_pc_windows_msvc`.
- `question/ask5.py <model> <variant>...`: tries wordings of Sift's question on 45 made-up files, against LM
  Studio. Run it from inside `question/`. `v12` is the wording in `guess.rs` (also in `task-new.txt`), on the
  18 files with a word that means two things. `v12+old` is the 14 names and 13 texts of `cases4.py`. `+kw`
  gives "Mise en forme" the keyword `éducation physique`. In the output `!` is wrong and sure, `x` wrong, `~`
  right but less sure than wanted. Change `TASK` in `guess.rs` only after the same trial, on the small model.
