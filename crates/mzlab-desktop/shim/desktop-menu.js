// Desktop app only (prepare.py puts it after desktop-shim.js): the macOS menu bar sends `menu-action` with an id (src/menu_table.rs) and this table
// runs the action the page already has, by the same entry point as its button or shortcut. The ids of this table are the ones of the menu, no others.
// An id `cmd.<id>` is not here: it runs the command `<id>` of BARRA.commands, the list of the toolbar and of Search. On macOS the page also tells the app
// which entries the open files allow (`menu_state`), by the rules of that list: the others are grey.
(() => {
  const T = window.__TAURI__;
  if (!T || !T.event) return;
  const g = window;
  const click = sel => { const b = document.querySelector(sel); if (b && !b.disabled) b.click(); };
  const view = v => { if (typeof g.setView === "function") g.setView(v); };
  const state = () => (typeof S !== "undefined" ? S : {});      // S, E, AZIONI, UIP... are `const` of classic scripts: names of the page, not properties of window
  const inView = v => state().view === v;
  // a page that must be on Data first (the loading screen and the file list live there)
  const onData = fn => { if (!inView("data")) { view("data"); setTimeout(fn, 150); } else fn(); };
  const example = key => onData(() => { if (typeof g.upload === "function" && typeof DEMO_SETS !== "undefined") g.upload([], "data", DEMO_SETS[key]); });
  const theme = v => { if (typeof uipDo !== "function") return; uipDo(() => { UIP.theme = v; }); uipSave(); TEMASOFT.run(uipApply); };
  const form = id => { click("#np-set"); setTimeout(() => click("#uip-" + id + "btn"), 120); };
  const LAST = "#last-session:not([hidden]) button:not(#last-drawing)";      // «Reopen last session» of the start page (session-last.js)
  const ACT = {
    "app.settings": () => click("#np-set"),
    "file.open": () => onData(async () => { if (g.MZLAB_PICK_FILES && typeof g.upload === "function") { const f = await g.MZLAB_PICK_FILES(); if (f.length) g.upload(f, "data"); } }),
    "file.folder": () => onData(() => { if (typeof CartPunt !== "undefined" && (CartPP.supported() || CartPP.S.native)) CartPunt.choose(); else click("#cartpick"); }),
    "file.link": () => onData(() => click("#linkpick")),
    "file.session": () => click(LAST),
    "file.example.full": () => example("full"),
    "file.example.ms2": () => example("ms2"),
    "file.example.mrm": () => example("mrm"),
    "file.example.hrms": () => example("hrms"),
    "file.example.gc": () => example("gc"),
    "file.export": () => { if (typeof AZIONI !== "undefined") AZIONI.run("app.esporta", { view: state().view || "data", p: typeof E !== "undefined" ? E.active : null }); },
    "file.closeall": () => onData(() => { if (typeof g.removeAllFiles === "function") g.removeAllFiles(); }),
    "view.data": () => view("data"),
    "view.flow": () => view("flow"),
    "view.draw": () => view("draw"),
    "view.sidebar": () => { if (typeof AZIONI !== "undefined") AZIONI.run("app.pannelli", { view: state().view || "data" }); },
    "view.theme.auto": () => theme("auto"),
    "view.theme.light": () => theme("light"),
    "view.theme.dark": () => theme("dark"),
    "help.tour": () => {
      if (!g.TOUR || (g.BANCO && g.BANCO.on())) return;
      if (inView("draw")) { g.TOUR.disegno(); return; }
      onData(() => { if (typeof E !== "undefined" && E.files.length) g.TOUR.inizia(1, 0); else g.TOUR.caricaEsempio(); });
    },
    "help.update": () => { if (g.DESKUPD) { g.DESKUPD.check(false); g.DESKUPD.release(true); } },
    "help.bug": () => form("bug"),
    "help.suggest": () => form("sug"),
  };
  // macOS: the green button and View > Full Screen do it, the header needs no third one
  if (/Macintosh/.test(navigator.userAgent)) document.head.append(Object.assign(document.createElement("style"), { textContent: "#fs-btn{display:none!important}" }));
  const command = id => (id.startsWith("cmd.") && typeof BARRA !== "undefined" && BARRA.byId(id.slice(4))) || null;
  // what an entry that needs files asks before it runs; the commands ask BARRA, as Search does
  const inData = () => inView("data") && !!(g.qqReady || state().sess);
  const CAN = {
    "file.session": () => !!document.querySelector(LAST),
    "file.export": () => AZIONI.ready(AZIONI.get("app.esporta"), { view: "data" }),
    "file.closeall": () => typeof E !== "undefined" && E.files.some(f => !f.gone),
    "view.sidebar": inData,
  };
  const can = id => { const c = command(id); return c ? BARRA.visible(c, true) && !BARRA.why(c) : !CAN[id] || !!CAN[id](); };
  T.event.listen("menu-action", ev => {
    const c = command(ev.payload), f = ACT[ev.payload];
    if (f) f();
    else if (c && can(ev.payload)) c.run();
    else if (c && BARRA.why(c) && typeof g.toast === "function") g.toast(BARRA.why(c));      // the files changed after the entry was drawn
  });
  // macOS only (the app answers with a list of ids there and an empty one elsewhere). The pointer leaves the page before it reaches the menu bar, so the state is read then,
  // and after a key, a click, a change of view and each redraw of the file list. Only what changed is sent.
  T.core.invoke("menu_ids").then(async ids => {
    if (!Array.isArray(ids) || !ids.length) return;
    let sent = {}, due = 0;
    const tell = () => {
      due = 0;
      const now = ids.map(id => { let on = false; try { on = can(id); } catch (_) { /* a part of the page not there yet */ } return [id, on]; }).filter(([id, on]) => sent[id] !== on);
      if (!now.length) return;
      for (const [id, on] of now) sent[id] = on;
      T.core.invoke("menu_state", { states: now }).catch(() => { sent = {}; });
    };
    const soon = () => { if (!due) due = setTimeout(tell, 150); };
    document.documentElement.addEventListener("mouseleave", tell);
    for (const n of ["pointerup", "keyup", "tpview"]) document.addEventListener(n, soon, true);
    addEventListener("focus", soon);
    const until = async test => { for (let i = 0; i < 600 && !test(); i++) await new Promise(r => setTimeout(r, 100)); return test(); };
    if (!await until(() => typeof BARRA !== "undefined" && typeof NEEDS !== "undefined" && typeof loadScript === "function" && document.readyState === "complete")) return;
    const sync = BARRA.syncMode;
    BARRA.syncMode = (...a) => { const r = sync(...a); soon(); return r; };
    await loadScript("search-commands.js").catch(() => {});      // Save Chart, Compare and Shortcuts live there
    tell();
    if (!g.qqReady && await until(() => g.qqReady)) tell();
  }).catch(() => { /* an app older than this page: its entries stay as they are */ });
  // Windows and Linux have no menu bar: the keys of the macOS menu (Cmd -> Ctrl, from the same table: `menu_keys`) run the same entries. The system's own items go to the window.
  const W = T.window && T.window.getCurrentWindow && T.window.getCurrentWindow();
  const full = async () => { if (!W) return; const on = !(await W.isFullscreen()); await W.setFullscreen(on); document.documentElement.classList.toggle("desk-fs", on); };
  const STD = { std_fullscreen: full, std_close: () => W && W.close(), std_quit: () => W && W.close() };
  const down = (keys, e) => {
    if (e.defaultPrevented || e.altKey || e.isComposing) return;
    for (const k of keys) {
      const p = k.combo.split("+"), key = p[p.length - 1];
      const mods = p.slice(0, -1);
      if ((mods.includes("Ctrl") !== (e.ctrlKey || e.metaKey)) || (mods.includes("Shift") !== e.shiftKey)) continue;
      if (e.key.toLowerCase() !== key.toLowerCase()) continue;
      const run = k.id.startsWith("std.") ? STD[k.id.replace(".", "_")] : ACT[k.id];
      if (!run) continue;
      e.preventDefault(); run();
      return;
    }
  };
  // the chemical editor is a frame with its own keyboard: its window gets the same keys, or none would answer while a molecule is being drawn
  const frame = (keys, f) => { try { if (f && f.id === "kframe" && f.contentWindow) f.contentWindow.addEventListener("keydown", e => down(keys, e)); } catch (_) { /* a frame that cannot be read has no keys */ } };
  T.core.invoke("menu_keys").then(keys => {
    if (!Array.isArray(keys) || !keys.length) return;
    addEventListener("keydown", e => down(keys, e));
    frame(keys, document.getElementById("kframe")); document.addEventListener("load", e => frame(keys, e.target), true);
  }).catch(() => { /* no list: no keys */ });
})();
