// @ts-strict
// Loader of the mzFinder package (internal name "TP Mine"): the engine, readers and views that Flow and the other tabs use; it has no tab of its own.
// This file is small and contains NO tool code. The tools are in the site in plain text (static/mzfinder/, written by tools/build_site.py
// from TP_Mine/) and are downloaded and run once the page is usable (idle after qqReady) or on the first use of a tool tab (the tab shows a loading note until they are ready). No switch, no password.
// static/mzfinder/indice.json = {early: [names, run first, before the data files], js: [names, run in this order], files: [names, given to the scripts as QTOOLS.ctx.files[name]], py: zip name}
// The scripts register their tools with window.QTOOLS.register(...). A tool registered with nav:true gets its own tab in the page header
// and a full page; others get a button in the floating bar.
// The tools are always on in the built site and the desktop app.
// The main navigation button is ready before the package. sito.js reads the opt-out before first paint.
(() => {
  "use strict";
  const canvasEnabled = !document.documentElement.classList.contains("sito-noflow");
  /** @type {any} */ (window).MZLAB_FLOW = canvasEnabled;
  const dropTabs = () => document.querySelectorAll("#nav [data-late]").forEach(b => b.remove());      // the tabs written in index.html have nothing behind them when Flow is off
  const BASE = new URL(".", document.currentScript ? /** @type {HTMLScriptElement} */ (document.currentScript).src : location.href).href;
  const DIR = BASE + "mzfinder/";

  // ---- registry: tools register themselves after the scripts are loaded. {id, name, icon (svg string), desc, open(body, ctx)}
  const tools = [];
  // true while the main scripts run: a tool registered then gets its tab when they are all done (turnOn), so its markup is drawn with the help (TPHELP) and the other later scripts in place
  let settling = false;
  const reg = window.QTOOLS = {
    ctx: /** @type {any} */ (null),                                     // set before the scripts run: {base: URL of the site static folder, meta, files}
    guidedPlan: /** @type {File | null} */ (null),                      // a saved plan opened on the Flow page, until its settings take it
    list: () => on ? tools.slice() : [],
    register(t) { if (!t || !t.id || typeof t.open !== "function") throw new Error("QTOOLS.register: id and open() are required"); const i = tools.findIndex(x => x.id === t.id); if (i >= 0) tools[i] = t; else tools.push(t); if (t.nav && on && !settling) addTab(t); render(); },
  };

  // scripts that are not needed at the start: TPLAZY.load("a.js", "b.js") runs them once, in this order, from static/mzfinder/lazy/ (the names are listed in indice.json under `lazy`)
  const lazyDone = /** @type {Map<string, Promise<void>>} */ (new Map());
  /** starts the downloads of all the names together (the script tags below then take the same download even while it runs: a preload; a `low` one is a plain fetch, because nobody uses it yet and a preload left unused makes the browser warn), so a long list costs one round trip, not one per file; a `low` priority is for files that nobody waits for yet @param {string[]} names @param {boolean} [low] */
  const warmLazy = (names, low) => { for (const n of names) if (!lazyWarm.has(n)) { lazyWarm.add(n); const url = DIR + "lazy/" + n; if (low) { fetch(url, { priority: "low" }).catch(() => lazyWarm.delete(n)); continue; } const l = document.createElement("link"); l.rel = "preload"; l.as = "script"; l.href = url; l.onload = l.onerror = () => l.remove(); document.head.appendChild(l); } };
  const lazyWarm = /** @type {Set<string>} */ (new Set());
  /** @param {...string} names @returns {Promise<void>} */
  const lazyLoad = async (...names) => { warmLazy(names); for (const n of names) { let p = lazyDone.get(n); if (!p) { p = runScript("lazy/" + n); lazyDone.set(n, p); p.catch(() => lazyDone.delete(n)); } await p; } };
  /** like load, but every name is claimed now, so a later load() of any of them waits for this same run @param {...string} names @returns {Promise<void>} */
  const lazyLoadNow = async (...names) => {
    warmLazy(names);
    const ps = runOrdered(names.map(n => "lazy/" + n), names.map(n => lazyDone.get(n)));
    names.forEach((n, i) => { if (!lazyDone.has(n)) { lazyDone.set(n, ps[i]); ps[i].catch(() => lazyDone.delete(n)); } });
    for (const p of ps) await p;
  };
  /** @type {any} */ (window).TPLAZY = { load: lazyLoad, loadNow: lazyLoadNow, warm: warmLazy, whenLoaded: () => loaded || Promise.resolve() };

  // never async=false: such tags join the page's single in-order queue behind carica.js's scripts (shell.js, the modules), so the tools would wait for the whole page
  /** @param {string} name @param {number} [again] @returns {Promise<void>} */
  function runScript(name, again) {          // a network hiccup on one file (ERR_FAILED under load) is tried once more before the whole package is given up
    return new Promise((/** @type {any} */ res, rej) => {
      const s = document.createElement("script");
      s.onload = () => { s.remove(); res(); };
      s.onerror = () => { s.remove(); if (!again) runScript(name, 1).then(res, rej); else rej(new Error("script " + name)); };
      // WebKit answers every later request of an address whose preload failed with that failure, until the page is reloaded: the second try has its own address
      s.src = DIR + name + (again ? "?again" : ""); document.head.appendChild(s);
    });
  }
  /** runs the names one after the other (each tag goes in when the previous one has run; their downloads are already started), a given promise in place of a name already running
   * @param {string[]} names @param {(Promise<void> | undefined)[]} [given] @param {() => Promise<void>} [gate] waited for before each script @returns {Promise<void>[]} */
  function runOrdered(names, given, gate) {
    let prev = Promise.resolve();
    return names.map((n, i) => { const g = given && given[i]; prev = g ? prev.then(() => g) : prev.then(gate).then(() => runScript(n)); return prev; });
  }

  // The idle start gives way to files on their way in (its downloads and scripts would delay the first chart); a tab or a caller that asks for the package ends that.
  let urgent = false;
  /** @type {() => void} */ let hurry = () => {};
  const hurried = new Promise(res => { hurry = () => { urgent = true; res(undefined); }; });
  let busyAt = 0;      // the last moment a file was on its way in: the first chart is drawn a little after that
  /** @returns {Promise<void>} */
  const calm = async () => {
    while (!urgent) {
      if (opening()) busyAt = Date.now();
      if (Date.now() - busyAt >= 1000) return;
      await Promise.race([hurried, new Promise(res => setTimeout(res, 200))]);
    }
  };

  // ---- launcher bar and tool host
  let bar = null, host = null, on = false, loaded = null;
  // resolved once the `early` scripts have run and their tabs exist: a click on such a tab (Flow) opens it then, not after the whole package
  /** @type {() => void} */ let earlyOk = () => {};
  const earlyDone = new Promise(res => { earlyOk = /** @type {() => void} */ (res); });
  const css = `#qt-bar{position:fixed;left:12px;bottom:12px;z-index:80;display:flex;gap:6px;align-items:center;background:var(--panel,#fff);border:1px solid var(--accent,#7a5c1e);border-radius:20px;padding:4px 10px;box-shadow:0 2px 10px rgba(0,0,0,.2);font:13px system-ui,sans-serif}
#qt-bar button{display:inline-flex;align-items:center;gap:5px;border:0;background:transparent;color:var(--accent,#7a5c1e);cursor:pointer;font:inherit;font-weight:600;padding:2px 4px}
#qt-bar button:hover{text-decoration:underline}
#qt-host{position:fixed;inset:0;z-index:90;background:var(--bg,#fff);display:none;flex-direction:column}
#qt-host.on{display:flex}
#qt-host .qt-hd{display:flex;align-items:center;gap:10px;padding:8px 14px;border-bottom:1px solid var(--line,#ccc)}
#qt-host .qt-hd b{font-size:calc(15px*var(--tz,1))}#qt-host .qt-hd .qt-x{margin-left:auto}
#qt-host .qt-bd{flex:1;overflow:auto;padding:14px}`;
  function ensureUi() {
    if (bar) return;
    const st = document.createElement("style"); st.textContent = css; document.head.appendChild(st);
    bar = document.createElement("div"); bar.id = "qt-bar"; bar.hidden = true; document.body.appendChild(bar);
    host = document.createElement("div"); host.id = "qt-host"; document.body.appendChild(host);
  }
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
  function render() {
    if (!bar) return;
    const floating = tools.filter(t => !t.nav);
    bar.hidden = !on || !floating.length;
    bar.innerHTML = floating.map(t => `<button data-t="${esc(t.id)}" title="${esc(t.desc || t.name)}">${t.icon || ""}${esc(t.name)}</button>`).join("");
    bar.querySelectorAll("button").forEach(b => b.onclick = () => openTool(tools.find(t => t.id === b.dataset.t)));
  }
  // a tab can be clicked before the page shell (shell.js) has run: the view is then shown here, and told to the shell as soon as it exists
  let early = /** @type {string | null} */ (null);
  const shellReady = () => typeof setView === "function" && typeof S !== "undefined" && typeof STATO !== "undefined";
  function syncView() {
    if (early === null) return;
    if (shellReady()) { const id = early; early = null; setView(id); } else setTimeout(syncView, 50);
  }
  const atFlow = () => /^#\/flow(\/|$)/.test(location.hash);
  /** @param {string} id */
  function openView(id) {
    if (shellReady()) { setView(id); return; }
    const first = early === null;
    early = id;
    for (const s of document.querySelectorAll("section[id^='v-']")) /** @type {HTMLElement} */ (s).hidden = s.id !== "v-" + id && !(id === "flow" && s.id === "v-data");      // Flow is inside Data: the side panel serves both
    document.documentElement.classList.toggle("in-flow", id === "flow");
    for (const k of ["start", "cancadd"]) { const e = document.getElementById(k); if (e) e.hidden = true; }
    document.querySelectorAll("#nav button").forEach(x => x.classList.toggle("on", /** @type {HTMLElement} */ (x).dataset.v === id));
    document.dispatchEvent(new CustomEvent("tpview", { detail: { view: id } }));
    if (first) syncView();
  }
  // tool with its own tab: button in #nav + full page section after the other views; opened lazily on the first visit
  const tabs = new Map();         // id -> {b, sec, fn}
  /** the text of the tab button: icon and name */
  const label = t => (t.icon ? t.icon + " " : "") + esc(t.name);
  function addTab(t) {
    if (t.id === "flow") return;                                  // the page of Flow is here from the start (flowPage) and opens the tool itself
    const nav = document.getElementById("nav"), anchor = document.getElementById("v-draw");
    const old = tabs.get(t.id);
    if (!nav || !anchor || old || document.getElementById("v-" + t.id)) return;
    const pre = /** @type {HTMLElement | null} */ (nav.querySelector(`[data-late][data-v="${t.id}"]`));
    const b = pre || document.createElement("button"); b.dataset.v = t.id; b.dataset.tname = t.name; b.title = t.desc || t.name;
    if (pre) pre.removeAttribute("data-late");
    else { b.innerHTML = label(t); b.style.display = "inline-flex"; b.style.alignItems = "center"; b.style.gap = "5px"; nav.appendChild(b); }
    const sec = document.createElement("section"); sec.id = "v-" + t.id; sec.setAttribute("role", "main"); sec.hidden = true; anchor.after(sec);
    /** @type {any} */ const x = { b, sec, fn: null, t, opened: false, late: !!pre };
    b.onclick = () => openView(t.id);
    x.fn = ev => {
      const show = ev.detail.view === t.id; sec.hidden = !show;
      if (show && !x.opened) { x.opened = true; openIn(x); }
      else if (show && x.t.onShow) try { x.t.onShow(); } catch (_) { /* ignore */ }
    };
    document.addEventListener("tpview", x.fn);
    tabs.set(t.id, x);
  }
  function openIn(x) { try { x.t.open(x.sec, reg.ctx); } catch (e_) { const e = /** @type {Lanciato} */ (e_); x.sec.textContent = "The tool failed: " + (e && e.message || e); } }
  function openTool(t) {
    host.innerHTML = `<div class="qt-hd">${t.icon || ""}<b>${esc(t.name)}</b><span class="muted sm">${esc(t.desc || "")}</span><button class="qt-x">Close</button></div><div class="qt-bd"></div>`;
    host.querySelector(".qt-x").onclick = () => { host.classList.remove("on"); if (t.close) try { t.close(); } catch (_) { /* ignore */ } host.innerHTML = ""; };
    host.classList.add("on");
    try { t.open(host.querySelector(".qt-bd"), reg.ctx); } catch (e_) { const e = /** @type {Lanciato} */ (e_); host.querySelector(".qt-bd").textContent = "The tool failed: " + (e && e.message || e); }
  }

  // ---- loading (once per page): index, then extra files + the scripts' downloads in parallel, then the scripts run in order
  /** @param {boolean} [low] started by the idle moment, not by a tab: low priority, so a script the page asks for meanwhile (loadScript) goes first; it also waits while files open */
  async function load(low) {
    const opt = () => low && !urgent ? { priority: /** @type {"low"} */ ("low") } : {};
    // a network hiccup (ERR_FAILED under load) on the index or a data file is tried once more, as the scripts below are
    /** @param {string} name @param {"json"|"text"} how @param {boolean} [again] @returns {Promise<any>} */
    const get = async (name, how, again) => { try { await calm(); const r = await fetch(DIR + name, opt()); if (!r.ok) throw new Error(name + " missing"); return await r[how](); } catch (e) { if (again) throw e; return get(name, how, true); } };
    const idx = await get("indice.json", "json");
    const early = idx.early || [], js = idx.js || [], names = idx.files || [];
    const files = {};
    reg.ctx = { base: BASE, meta: idx.meta || {}, files };
    await calm();
    const warm = [...early, ...js].map(n => fetch(DIR + n, opt()).catch(() => null));     // starts all downloads now (early ones first); the script tags below then hit the cache
    for (const n of early) await calm().then(() => runScript(n));                   // scripts that need neither the data files nor the other scripts (the Flow tab): they draw while the rest downloads
    if (on) showTabs();                                           // their tabs (Flow) appear now, not after the whole package
    earlyOk();
    const texts = await Promise.all(names.map(n => get(n, "text")));
    names.forEach((n, i) => { files[n] = texts[i]; });
    await Promise.all(warm);
    settling = true;
    try { await Promise.all(runOrdered(js, undefined, calm)); } finally { settling = false; }
  }
  function showTabs() {
    for (const t of tools) if (t.nav) addTab(t);
    render();
  }
  // one promise for the whole package: the idle start, a tab click and a tpview event all land here, so the downloads happen once
  async function ensureLoaded(/** @type {boolean} */ low = false) {
    if (!on) return;
    if (!low) hurry();
    if (!loaded) loaded = load(low === true);
    try { await loaded; } catch (e) {
      loaded = null; console.error("mzFinder package failed to load:", e);
      return;
    }
    if (!on) return;
    showTabs();
  }
  // for callers (tests, tools) that need the package without opening a tab: same promise as the idle start
  /** @type {any} */ (reg).ensure = ensureLoaded;
  // the package downloads after the page is usable (qqReady, then an idle moment), or at once when a tool tab is used first
  const BUILTIN = new Set(["data", "draw"]);
  // Flow is one page: the guided settings first, and the canvas (every step) over it when the user asks for it. The section is made at the start, so a click never waits.
  // `?flow=0` takes away the canvas only.
  /** The button of the Flow page for several analyses of one study, and the line that tells a failure. */
  function studyButton() {
    const study = document.createElement("button"), said = document.createElement("span");
    said.setAttribute("role", "status");
    study.type = "button";
    study.id = "flow-study-open";
    study.textContent = I18N.t("flow.study.open");
    study.title = I18N.t("flow.study.open.tip");
    study.onclick = async () => {
      try {
        await ensureLoaded();
        await lazyLoad("flow-button.js", "flow-button-package.js", "flow-button-study.js");
        const boot = /** @type {any} */ (reg);
        await boot.flowBoot(boot.ctx);
        boot.guided.study();
      } catch (error) { console.error("Study dialog:", error); said.textContent = I18N.t("flow.page.broken"); }
    };
    return [study, said];
  }
  function flowPage() {
    const tab = document.getElementById("flow-start");
    if (!tab) return;
    tab.removeAttribute("data-late");
    /** @param {string} tag @param {string} id @param {string} [key] the text @param {(() => void)} [run] */
    const mk = (tag, id, key, run) => {
      const e = document.createElement(tag);
      if (id) e.id = id;
      if (key) e.textContent = I18N.t(key);
      if (run) { /** @type {HTMLButtonElement} */ (e).type = "button"; e.onclick = run; }
      return e;
    };
    const sec = mk("section", "v-flow"), page = mk("div", "flow-page"), head = mk("div", ""), bar = mk("div", ""), none = mk("div", ""), host = mk("div", "flow-guided"), canvas = mk("div", "flow-canvas");
    sec.setAttribute("aria-label", "Flow");
    sec.hidden = canvas.hidden = none.hidden = true;
    const title = mk("h1", ""), advanced = mk("button", "flow-advanced", "flow.page.advanced", openCanvas), back = mk("button", "flow-back", "flow.page.back", closeCanvas);
    title.textContent = "Flow";
    const canvasTitle = mk("h1", "");                             // the canvas hides the page and its title: the view keeps a level-one heading for screen readers
    canvasTitle.className = "sr-only"; canvasTitle.textContent = "Flow";
    const pick = /** @type {HTMLInputElement} */ (mk("input", "flow-open-file")), open = mk("button", "flow-open", "flow.page.open", () => pick.click()), last = mk("button", "flow-last", "flow.page.last", () => load("last"));
    advanced.title = I18N.t("flow.page.advanced.tip"); open.title = I18N.t("flow.page.open.tip");
    pick.type = "file"; pick.accept = ".flowpkg,.json,.mzflow,.csv,.tsv,.txt,.mgf,.mztab"; pick.multiple = true; pick.hidden = last.hidden = true;
    // one saved result or plan, or the tables of another program: they are read together
    pick.onchange = () => { const all = [...pick.files || []]; pick.value = ""; if (all.length) load(all.find(f => /\.(flowpkg|json|mzflow)$/i.test(f.name)) || all); };
    head.className = "fp-hd"; none.className = "fp-none";
    bar.className = "fp-bar";
    bar.append(last, open, pick, ...studyButton(), advanced);
    head.append(title, bar);
    const examples = mk("button", "", "load.demo.button", () => {
      const menu = document.getElementById("demobtn");
      if (!menu?.checkVisibility?.()) openView("data");      // the panel beside the page has the same menu
      if (menu?.getAttribute("aria-expanded") === "false") menu.click();
      menu?.focus();
    });
    const said = mk("p", "", "flow.page.none");
    said.setAttribute("role", "status");
    const raw = mk("button", "", "flow.page.files", () => typeof pickFiles === "function" ? pickFiles() : openView("data"));
    raw.className = "fp-files";
    const traces = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    traces.setAttribute("aria-hidden", "true");
    traces.setAttribute("viewBox", "0 0 240 64");
    for (const offset of [16, 8, 0]) {
      const line = document.createElementNS(traces.namespaceURI, "path");
      line.setAttribute("transform", `translate(0 ${offset})`);
      line.setAttribute("d", "M2 46H39C50 46 50 29 55 29S60 46 70 46H93C107 46 107 3 115 3S123 46 136 46H155C163 46 166 21 171 21S177 46 186 46H238");
      traces.append(line);
    }
    open.setAttribute("aria-description", open.title);
    none.append(traces, said, raw, " ", examples);
    const offer = () => { examples.hidden = !document.getElementById("demobtn") || !!(typeof ST !== "undefined" && ST.files?.length); };   // the examples are for an empty list
    page.append(head, none, host);
    sec.append(page, canvasTitle, canvas);
    (document.getElementById("v-data") || document.body).append(sec);      // beside the side panel, in the place of the work area
    /** @type {HTMLElement} */ (tab.closest("header") || document.body).prepend(back);
    tab.onclick = () => openView("flow");

    let shown = false, overlay = false, opened = false;
    const at = (/** @type {string} */ event, /** @type {(ev: any) => void} */ run) => document.addEventListener(event, run);
    const { refresh, load } = flowGuide(host, none, over => shown && (over || !overlay), () => { overlay = false; openView("flow"); }, { open, last }, said, titles(head, bar));
    at("flowpkg", ev => load(ev.detail));   // dropped on the window (drop-unico.js)
    const layout = () => {
      sec.hidden = !shown;
      page.hidden = overlay; canvas.hidden = canvasTitle.hidden = !overlay;
      document.documentElement.classList.toggle("flow-canvas", shown && overlay);
    };
    function openCanvas() {
      overlay = true; layout(); back.focus();
      if (opened) return;
      opened = true;
      const all = ensureLoaded();
      // the tool is an `early` script: it draws its skeleton before the rest of the package is in
      Promise.race([earlyDone, all]).then(() => {
        const t = tools.find(x => x.id === "flow");
        if (t) t.open(canvas, reg.ctx);
        else { opened = false; canvas.textContent = I18N.t("flow.page.failed"); }
      });
    }
    function closeCanvas() { overlay = false; layout(); refresh(); advanced.focus(); }
    at("tpview", ev => { shown = ev.detail.view === "flow"; layout(); });
    for (const event of ["filelist", "stato:cambiato", "change", "tpview"]) { at(event, refresh); at(event, offer); }
    if (atFlow()) openView("flow");                               // its own address: the section did not exist when the shell read it
  }
  /** One title in view: the open settings or results have theirs, and the buttons of the page stand in that row.
   * @param {HTMLElement} head the title of the page @param {HTMLElement} bar its buttons @returns {(dialog: Element | null) => void} */
  const titles = (head, bar) => dialog => {
    head.hidden = !!dialog;
    if (!dialog) { if (bar.parentElement !== head) head.append(bar); } else if (bar.parentElement !== dialog) dialog.querySelector("h2")?.after(bar);
  };
  // a file on screen before its index is ready (`_pre`, tic-provvisorio.js) cannot run yet
  const openFiles = () => typeof E === "undefined" ? [] : /** @type {any[]} */ (E.files || []);
  const opening = () => typeof UPBUSY !== "undefined" && UPBUSY > 0 || typeof OPENNOW !== "undefined" && OPENNOW.busy() > 0 || openFiles().some(f => f?._pre);
  /** The names of the files that can run. Data opens only the first trace by default: a checked file still belongs to the batch. */
  function readyNames() {
    const rows = typeof ST === "undefined" ? [] : /** @type {any[]} */ (ST.files || []);
    const selected = new Map(rows.map(r => [r.name, r.use]));
    const names = new Set();
    for (const f of openFiles()) {
      if (!f || f.gone || f._pre || !f.file) continue;
      const name = String(f.file).split("#")[0];
      if (name && (selected.get(name) ?? (f.vis !== false))) names.add(name);
    }
    return /** @type {string[]} */ ([...names]);
  }
  /** The ready files and the ones on their way in. @param {string[]} ready */
  const allNames = ready => new Set([...ready, ...(typeof OPENNOW === "undefined" ? [] : /** @type {string[]} */ (OPENNOW.incoming()))]);
  /** What the page of Flow holds: the settings of the files checked in Data, then the run and its results. Returns the refresh.
   * @param {HTMLElement} host @param {HTMLElement} none the text for no file @param {(over?: boolean) => boolean} visible `over`: also under Advanced @param {() => void} show
   * @param {{ open: HTMLElement, last: HTMLElement }} buttons they open a result that exists: a saved file, the last batch @param {HTMLElement} said the line of `none` that gives the reason
   * @param {(dialog: Element | null) => void} headed */
  function flowGuide(host, none, visible, show, buttons, said, headed) {
    let waits = 0, now = false, wait = false;      // now: the user goes on with the files that are ready; wait: the first settings wait for files that are opening
    const use = document.createElement("button");
    use.type = "button";
    use.onclick = () => { now = true; refresh(); };
    said.after(use, " ");
    /** Why there are no settings yet. @param {boolean} busy @param {string[]} ready */
    function reason(busy, ready) {
      const k = ready.length, n = allNames(ready).size, many = busy && n > 1;
      const key = many ? "flow.files.ready" : busy ? "load.flow.opening" : reg.guidedPlan ? "flow.plan.waits" : openFiles().length ? "flow.page.unused" : "flow.page.none", text = I18N.t(key, { name: reg.guidedPlan?.name, k, n });
      none.classList.toggle("fp-empty", key === "flow.page.none");
      if (said.textContent !== text) said.textContent = text;
      use.hidden = !many || !k || k === n;
      use.textContent = I18N.t(k === 1 ? "flow.files.now.one" : "flow.files.now", { k });
    }
    // "" nothing on the page · settings · run · results · failed. Only the settings follow the files checked in Data.
    let phase = "", asked = "";
    const held = () => phase === "run" || phase === "results";
    /** a result to open as soon as the page is free @type {File | File[] | "last" | null} */ let next = null;
    /** @type {any} */ const guide = {
      host, visible, show, headed, ensure: ensureLoaded, cancel: null, more: null,
      /** @param {string} p */ phase(p) { phase = p; look(); },
    };
    const checkLast = watchLastBatch(buttons.last, visible, held);
    // a run in progress keeps the page; the last batch is offered while its results are not in view
    function look() {
      headed(host.querySelector("#flow-review[open]"));
      /** @type {HTMLButtonElement} */ (buttons.open).disabled = phase === "run";
      checkLast();
    }
    /** @param {File | File[] | "last"} source */
    function load(source) {
      show();
      if (phase === "run") return;
      if (source !== "last" && !Array.isArray(source) && !/\.flowpkg$/i.test(source.name)) {      // a plan: the settings take it (flow-button-canvas.js), now or when files are open
        reg.guidedPlan = source;
        document.dispatchEvent(new CustomEvent("flowplan"));
        if (phase === "settings") return;
      } else next = source;
      // An open visit ends first: its end calls refresh, which takes `next`.
      if (phase === "settings" || phase === "results") guide.cancel?.();
      else { phase = ""; refresh(); }
    }
    /** While files are opening the open settings stay as they are, and the first ones wait for all the files: a list that grows would start them again at each file. */
    function refresh(/** @type {any} */ again = 0) {
      clearTimeout(waits);
      if (!visible(wait)) return;      // Advanced opened during the wait takes the plan of these settings, so the wait goes on under it
      if (again !== true) look();
      const selected = readyNames(), key = selected.join("\n"), busy = opening(), mine = asked.split("\n");
      if (busy && !held()) waits = window.setTimeout(refresh, 500, true);      // no event tells that a loading ended
      now &&= busy;
      const stay = phase === "settings" && busy && mine.every(n => selected.includes(n)); wait = busy && !now && !next && phase !== "settings";
      none.hidden = !!selected.length && !wait || held();
      if (!none.hidden) reason(busy, selected);
      const label = I18N.t(!next && !none.hidden && none.classList.contains("fp-empty") ? "flow.page.import" : "flow.page.open");
      if (buttons.open.textContent !== label) buttons.open.textContent = label;
      guide.more?.(stay ? allNames(selected).size - mine.length : 0);
      if (phase === "settings") { if (key !== asked && !stay) guide.cancel?.(); return; }
      if (held() || (phase === "failed" && key === asked)) return;
      headed(null); host.replaceChildren();
      asked = key; phase = "";
      if (next) { const source = next; next = null; none.hidden = true; visit("results", ["flow-button-package.js"], () => /** @type {any} */ (reg).guidedOpen(guide, source)); }
      else if (selected.length && !wait) visit("settings", [], () => /** @type {any} */ (reg).guidedFlow(guide, selected));
    }
    /** @param {string} state @param {string[]} more scripts @param {() => Promise<void>} run */
    async function visit(state, more, run) {
      phase = state; guide.cancel = guide.more = null; look();
      host.textContent = I18N.t("flow.page.wait");
      try {
        await lazyLoad("flow-button.js", "flow-button-steps.js", "flow-button-map.js", "flow-button-signals.js", "flow-button-wait.js", "flow-button-roles.js", "flow-button-ticks.js", "flow-button-files.js", "flow-button-rows.js", "flow-button-suspects.js", "flow-button-lists.js", "flow-button-traits.js", "flow-button-course.js", "flow-button-conditions.js", "flow-button-order.js", "flow-button-tolerance.js", "flow-button-picks.js", "flow-button-setup-css.js", "flow-button-tp.js", "flow-button-libraries.js", "flow-button-degradation.js", "flow-button-dialog.js", "flow-button-result.js", "flow-button-queue.js", ...more);
        // The selection can change during this download, when there is no page to cancel yet: start again from it. The same for a result to open.
        if (next || (state === "settings" && !opening() && readyNames().join("\n") !== asked)) { phase = ""; return refresh(); }
        await run();
        phase = "";
      } catch (error) {
        console.error("Flow page:", error);
        headed(null); host.textContent = I18N.t("flow.page.broken");
        phase = "failed";
      }
      refresh();
    }
    return { refresh, load };
  }
  /** @param {HTMLElement} last @param {() => boolean} visible @param {() => boolean} held */
  function watchLastBatch(last, visible, held) {
    let checkId = 0;
    function checkLast() {
      const id = ++checkId;
      if (held()) last.hidden = true;
      else lastBatch().then(there => { if (id === checkId) last.hidden = !there || held(); });
    }
    // A different tab can write or remove the batch while this page keeps its settings.
    function onReturn() {
      if (!document.hidden && visible() && !held()) checkLast();
    }
    window.addEventListener("focus", onReturn);
    document.addEventListener("visibilitychange", onReturn);
    return checkLast;
  }
  /** Whether a batch left its results in the storage of the browser (flow-web-batch.js). */
  async function lastBatch() {
    try {
      if (window.MZLAB_DESKTOP) {      // the folder of the engine of the app
        const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
        const has = async (/** @type {string} */ run) => (await fetch(base + "rpc", { method: "POST", body: JSON.stringify({ op: "flow/batch/read", run, path: "batch.json" }) })).ok;
        return await has("") || await has("compare-1") || await has("queue-2");
      }
      const root = await navigator.storage.getDirectory();
      const has = async (/** @type {string[]} */ ...path) => { let dir = root; for (const n of ["mzlab", "flow", ...path]) dir = await dir.getDirectoryHandle(n); await dir.getFileHandle("batch.json"); return true; };
      return await has("batch").catch(() => has("runs", "compare-1", "out")).catch(() => has("runs", "queue-2", "out"));
    } catch (_) { return false; }
  }
  function turnOn() {
    on = true; ensureUi(); flowPage();
    // a click that came before this script ran (first-paint.js keeps it): replayed now, so it is not lost while the page's own scripts load
    const pending = /** @type {any} */ (window).MZLAB_LATE_CLICK; /** @type {any} */ (window).MZLAB_LATE_CLICK = null;
    if (pending) openView(pending);
    if (!canvasEnabled) return;                                   // no download before Flow is used
    // a picked or dropped file counts at once: upload() says it is busy only after it has looked at the file
    const given = () => { busyAt = Date.now(); };
    document.addEventListener("change", ev => { if (/** @type {HTMLInputElement} */ (ev.target).type === "file") given(); }, true);
    document.addEventListener("drop", given, true);
    document.addEventListener("tpview", ev => { const v = /** @type {CustomEvent} */ (ev).detail.view; if (!BUILTIN.has(v)) ensureLoaded(); });
    const idle = () => { const run = () => { if (!/** @type {any} */ (window).LEGGERA?.on()) ensureLoaded(true); };      /* Light mode: loaded on first use */ (window.requestIdleCallback || (f => setTimeout(f, 1000)))(run, { timeout: 3000 }); };
    // without an engine qqReady never comes (plain web folder, failed engine): start anyway after a long delay
    const t0 = Date.now();
    const wait = setInterval(() => { if (window.qqReady || Date.now() - t0 > 15000) { clearInterval(wait); idle(); } }, 200);
  }
  const start = () => {
    if (window.MZLAB_BROWSER || window.MZLAB_DESKTOP) { if (!on) turnOn(); return; }
    dropTabs();
    if (atFlow()) { history.replaceState(null, "", "#/data"); openView("data"); }
  };      // only in the built site and the desktop app (the plain web folder has no static/mzfinder/), unless explicitly disabled
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start); else start();
})();
