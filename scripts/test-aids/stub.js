// Stands in for the core, with made-up data, so that the built page can be looked at in a plain browser.
(() => {
  const q = new URLSearchParams(location.search);
  const label = q.get("w") ?? "settings";
  const dark = q.get("dark") === "1";
  const theme = {light: q.get("light") ?? "system", dark: q.get("darkTheme") ?? "system"};
  const real = window.matchMedia.bind(window);
  window.matchMedia = (query) => query.includes("prefers-color-scheme: dark")
    ? {matches: dark, addEventListener() {}, removeEventListener() {}} : real(query);
  localStorage.setItem("shelf.theme", JSON.stringify(theme));
  localStorage.setItem("shelf.tab", q.get("tab") ?? "sift");
  if (q.get("page")) window.__SHELF_SETTINGS_PAGE__ = q.get("page");
  document.documentElement.style.background = dark ? "#2a2a2c" : "#ececee";
  if (label !== "settings") { document.documentElement.style.width = "320px"; document.documentElement.style.height = "460px"; }
  const F = ["Chimie", "English", "Histoire", "Physique", "Travail de session"];
  const choices = (first, extra = {}) => [first, ...F.filter((f) => f !== first)].filter(Boolean)
    .map((name, i) => ({name, path: "/school/" + name, place: F.indexOf(name), named: false, ...(i === 0 && first ? extra : {})}));
  const now = Date.now();
  const file = (name, size, ago, list, asking = false) => ({path: "/dl/" + name, name, size, arrived: now - ago * 60000, choices: list, asking});
  const fresh = [
    file("devoir 4 - cinématique.docx", 48000, 2, choices("Physique", {model: {sure: true, reason: "kinematics is a physics topic"}})),
    file("Physique - labo 3.pdf", 1200000, 11, choices("Physique", {named: true})),
    file("essay draft v2.docx", 52000, 40, choices("English", {model: {sure: false, reason: "an essay, perhaps for English"}})),
    file("scan_0042.pdf", 640000, 55, choices(null), true),
    file("IMG_2291.png", 2400000, 130, choices(null)),
  ];
  // `&older=1`: older downloads and hidden files too, for the summary, its sheet, and the search.
  const older = q.get("older") !== "1" ? [] : [
    file("Labo 2 - chute libre.pdf", 910000, 3000, choices("Physique", {named: true})),
    file("Résumé de lecture.docx", 48000, 4400, choices(null)),
    file("notes chimie.pdf", 220000, 6000, choices("Chimie", {named: true})),
  ];
  const hidden = q.get("older") !== "1" ? [] : [{name: "vieux labo.zip", arrived: now - 9000 * 60000}];
  // The shelf: rows with no group (`&loose=0` for none), then groups (`&groups=0` for none). It is changed by the
  // stand-ins below as the core would change it, so that a script can click through the view (`&act=`).
  const row = (id, name, size, extra = {}) => ({id, path: "/school/" + name, name, size, isDir: false, missing: false, ...extra});
  const shelf = {items: [], groups: []};
  if (q.get("tab") === "shelf") {
    if (q.get("loose") !== "0") shelf.items = [row(1, "IMG_2291.png", 2400000), row(2, "budget.xlsx", 31000),
      row(3, "A name long enough that it has to be cut short at the end.docx", 52000)];
    if (q.get("groups") !== "0") shelf.groups = [
      {id: 10, name: "English", folded: false, items: [row(11, "Macbeth - act 3.pptx", 4200000), row(12, "Poetry devices.pptx", 2700000)]},
      {id: 20, name: "Physique", folded: false, items: [row(21, "Labo 4 - pendule.pdf", 1200000), row(22, "Formules.pdf", null, {missing: true})]},
      {id: 30, name: "Histoire", folded: true, items: [row(31, "Travail de session", null, {isDir: true})]},
      {id: 40, name: "Chimie", folded: false, items: []},
    ];
  }
  let nextId = 100, removed = null;
  const group = (id) => shelf.groups.find((g) => g.id === id);
  const take = (id) => {
    for (const list of [shelf.items, ...shelf.groups.map((g) => g.items)]) {
      const at = list.findIndex((r) => r.id === id);
      if (at >= 0) return list.splice(at, 1)[0];
    }
  };
  const shelfAnswers = {
    shelf_items: () => shelf, shelf_preview: () => { throw "No picture for this file."; },
    shelf_open: () => null, shelf_show: () => null,
    shelf_remove: ({id}) => { take(id); return shelf; },
    shelf_add: ({paths, group: to}) => {
      for (const path of paths) (to == null ? shelf.items : group(to).items).push(row(nextId++, path.split("/").pop(), 1000));
      return shelf;
    },
    shelf_keep_as_group: ({name}) => { shelf.groups.unshift({id: nextId++, name, folded: false, items: shelf.items.splice(0)}); return shelf; },
    shelf_move: ({id, group: to}) => {
      const moved = take(id);
      if (to == null) shelf.items.push(moved); else { group(to).items.push(moved); group(to).folded = false; }
      return shelf;
    },
    shelf_move_to_new_group: ({id}) => {
      const made = {id: nextId++, name: "New group", folded: false, items: [take(id)]};
      shelf.groups.unshift(made);
      return {shelf, group: made.id};
    },
    shelf_rename_group: ({id, name}) => { group(id).name = name; return shelf; },
    shelf_fold_group: ({id, folded}) => { group(id).folded = folded; return shelf; },
    shelf_remove_group: ({id}) => {
      const at = shelf.groups.findIndex((g) => g.id === id);
      removed = {at, group: shelf.groups.splice(at, 1)[0]};
      return shelf;
    },
    shelf_restore_group: () => { if (removed) shelf.groups.splice(removed.at, 0, removed.group); removed = null; return shelf; },
    // The button at the bottom: `&front=PowerPoint` puts that app in front. A click adds two made-up files once,
    // then says they are there. `&answer=denied` is a no from macOS, `&answer=gone` a file that is not on this Mac.
    shelf_front_app: () => q.get("front"),
    shelf_add_open: ({from}) => {
      if (q.get("answer") === "denied") throw `Shelf does not have permission to ask ${from}.`;
      if (q.get("answer") === "gone") return {shelf, note: null, trouble: "Could not find Novel study.pptx."};
      const names = ["Persuasive speech.pptx", "Debate rules.pptx"].filter((n) => !shelf.items.some((r) => r.name === n));
      for (const name of names) shelf.items.push(row(nextId++, name, 3100000));
      return {shelf, note: names.length ? null : "Already on the shelf.", trouble: null};
    },
    shelf_open_group: ({id}) => {
      const gone = group(id).items.filter((r) => r.missing);
      if (gone.length) throw `Could not find ${gone[0].name}.`;
      return null;
    },
  };
  const down = q.get("down") === "1";
  const away = q.get("away") === "1";
  const ai = {problem: null, server: away ? "http://192.168.1.20:1234" : "http://localhost:1234", elsewhere: away, model: q.get("model") ?? "", sift: true,
    models: down ? [] : ["gemma-4-e4b-it-mlx", "qwen3.6-35b-a3b-mlx"], trouble: down ? "No answer at this address." : null};
  const general = {modules: [
    {id: "shelf", name: "Shelf", about: "A place to put your files while you move them around", on: true, running: true},
    {id: "sift", name: "Sift", about: "Moves downloaded files into your folders in one click", on: true, running: true},
    {id: "ai", name: "AI", about: "Guesses a file's folder with a model that runs on this computer", on: true, running: true}], theme, problem: null};
  // The Sift page's folders: one of folders, with a keyword out of sight, one by itself, and one that is not there.
  const cards = q.get("cards") === "0" ? [] : [
    {path: "~/School/Session 3", inside: true, name: "", keywords: [], ownName: "Session 3", problem: null,
      found: F.slice(0, 4).map((name) => ({name, label: name, keywords: name === "Physique" ? ["labo", "pendule"] : []}))},
    {path: "~/Documents/Taxes 2026", inside: false, name: "Taxes", keywords: ["invoice", "receipt"], found: [], ownName: "Taxes 2026", problem: null},
    {path: "~/Old/Stage", inside: false, name: "", keywords: [], found: [], ownName: "Stage", problem: "This folder is not there."}];
  const stored = (file, title, about, size, verb) => ({file, title, about, detail: null, size, large: size >= 1048576, verb,
    warning: verb ? "This cannot be undone." : null});
  const storage = {folder: "~/Library/Application Support/shelf", files: [
    stored("settings.json", "Settings", "Your folders, keywords and choices.", 840, "Reset"),
    stored("actions.json", "Action log", "What was moved, for Undo.", q.get("large") === "1" ? 1300000 : 5200, "Clear"),
    stored("skipped.json", "Files put aside", "The files you hid in Sift.", 0, "Clear"),
    stored("shelf.json", "Shelf", "The files kept on the shelf.", 610, null)]};
  const setup = {problem: null, cards, watched: {path: "~/Downloads", name: "Downloads", chosen: false, problem: null}, hideDays: 180, notify: true, autoMove: q.get("auto") === "1", mayNotify: "allowed"};
  const answers = {
    panel_theme: () => theme, panel_asked_tab: () => null, settings_general: () => general, settings_need_a_look: () => [],
    modules_running: () => [{id: "shelf", name: "Shelf"}, {id: "sift", name: "Sift"}, {id: "ai", name: "AI"}],
    ...shelfAnswers,
    sift_filed_unseen: () => [], sift_settings: () => setup,
    sift_list: () => ({state: "ready", fresh, older, hidden}), sift_in_view: () => null,
    sift_preview: () => { throw "No picture for this file."; },
    ai_settings: () => ai, storage_files: () => storage,
    sift_model_tally: () => "The model was right 12 times out of 15. When sure: 9 out of 9.",
    sift_try_model: () => { if (down) throw "No answer at this address."; return "\"devoir 4 - cinématique.docx\": Physique, sure. 1.1 s."; },
  };
  // What the page listens for, so that a script can send it an event as the core would: files held over the panel
  // are `emit("tauri://drag-over", {position: {x: 100, y: 200}})`, a drop `emit("tauri://drag-drop", {paths, position})`.
  let next = 1;
  const callbacks = {}, listeners = [];
  window.emit = (event, payload) => listeners.filter((l) => l.event === event).forEach((l) => callbacks[l.handler]({event, id: 0, payload}));
  window.__TAURI_INTERNALS__ = {
    metadata: {currentWindow: {label}, currentWebview: {label, windowLabel: label}},
    transformCallback: (callback) => { callbacks[next] = callback; return next++; }, unregisterCallback() {}, convertFileSrc: (path) => path,
    invoke: async (command, args) => {
      if (command === "plugin:event|listen") listeners.push(args);
      if (command.startsWith("plugin:")) return next++;
      if (!(command in answers)) throw `no stand-in for ${command}`;
      return JSON.parse(JSON.stringify(answers[command](args ?? {})));
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
  // For `&act=`: `type("labo pdf")` types in the search bar, the panel's or the settings window's, as the keyboard
  // would.
  window.type = (text) => {
    const bar = document.querySelector(".panel_search input");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(bar, text);
    bar.dispatchEvent(new Event("input", {bubbles: true}));
  };
  const act = q.get("act");
  if (act) window.addEventListener("load", () => setTimeout(() => new Function(act)(), 300));
})();
