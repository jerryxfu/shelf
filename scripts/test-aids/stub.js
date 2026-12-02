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
  localStorage.setItem("shelf.tab", "sift");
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
  const down = q.get("down") === "1";
  const ai = {problem: null, server: "http://localhost:1234", model: q.get("model") ?? "", sift: true,
    models: down ? [] : ["gemma-4-e4b-it-mlx", "qwen3.6-35b-a3b-mlx"], trouble: down ? "No answer at this address." : null};
  const general = {modules: [
    {id: "shelf", name: "Shelf", about: "A place to put your files while you move them around", on: true, running: true},
    {id: "sift", name: "Sift", about: "Moves downloaded files into your folders in one click", on: true, running: true},
    {id: "ai", name: "AI", about: "Guesses a file's folder with a model that runs on this computer", on: true, running: true}], theme, problem: null};
  const setup = {problem: null, cards: [], watched: {path: "~/Downloads", name: "Downloads", chosen: false, problem: null}, hideDays: 180, notify: true, autoMove: q.get("auto") === "1", mayNotify: "allowed"};
  const answers = {
    panel_theme: () => theme, panel_asked_tab: () => null, settings_general: () => general, settings_need_a_look: () => [],
    modules_running: () => [{id: "shelf", name: "Shelf"}, {id: "sift", name: "Sift"}, {id: "ai", name: "AI"}],
    shelf_items: () => [], sift_filed_unseen: () => [], sift_settings: () => setup,
    sift_list: () => ({state: "ready", fresh, older: [], hidden: []}),
    sift_preview: () => { throw "No picture for this file."; },
    ai_settings: () => ai,
    sift_model_tally: () => "The model was right 12 times out of 15.",
    sift_try_model: () => { if (down) throw "No answer at this address."; return "\"devoir 4 - cinématique.docx\": Physique, sure. 1.1 s."; },
  };
  let next = 1;
  window.__TAURI_INTERNALS__ = {
    metadata: {currentWindow: {label}, currentWebview: {label, windowLabel: label}},
    transformCallback: () => next++, unregisterCallback() {}, convertFileSrc: (path) => path,
    invoke: async (command, args) => {
      if (command.startsWith("plugin:")) return next++;
      if (!(command in answers)) throw `no stand-in for ${command}`;
      return JSON.parse(JSON.stringify(answers[command](args ?? {})));
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
  const act = q.get("act");
  if (act) window.addEventListener("load", () => setTimeout(() => new Function(act)(), 300));
})();
