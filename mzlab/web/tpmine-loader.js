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
      s.src = DIR + name; document.head.appendChild(s);
    });
  }
  /** runs the names one after the other (each tag goes in when the previous one has run; their downloads are already started), a given promise in place of a name already running
   * @param {string[]} names @param {(Promise<void> | undefined)[]} [given] @returns {Promise<void>[]} */
  function runOrdered(names, given) {
    let prev = Promise.resolve();
    return names.map((n, i) => { const g = given && given[i]; prev = g ? prev.then(() => g) : prev.then(() => runScript(n)); return prev; });
  }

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
  /** @param {string} id */
  function openView(id) {
    if (shellReady()) { setView(id); return; }
    const first = early === null;
    early = id;
    for (const s of document.querySelectorAll("section[id^='v-']")) /** @type {HTMLElement} */ (s).hidden = s.id !== "v-" + id;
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
    if (t.id === "flow" && !canvasEnabled) return;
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
  /** @param {boolean} [low] started by the idle moment, not by a tab: low priority, so a script the page asks for meanwhile (loadScript) goes first */
  async function load(low) {
    const opt = low ? { priority: /** @type {"low"} */ ("low") } : {};
    // a network hiccup (ERR_FAILED under load) on the index or a data file is tried once more, as the scripts below are
    /** @param {string} name @param {"json"|"text"} how @param {boolean} [again] @returns {Promise<any>} */
    const get = async (name, how, again) => { try { const r = await fetch(DIR + name, opt); if (!r.ok) throw new Error(name + " missing"); return await r[how](); } catch (e) { if (again) throw e; return get(name, how, true); } };
    const idx = await get("indice.json", "json");
    const early = idx.early || [], js = idx.js || [], names = idx.files || [];
    const files = {};
    reg.ctx = { base: BASE, meta: idx.meta || {}, files };
    const warm = [...early, ...js].map(n => fetch(DIR + n, opt).catch(() => null));     // starts all downloads now (early ones first); the script tags below then hit the cache
    for (const n of early) await runScript(n);                     // scripts that need neither the data files nor the other scripts (the Flow tab): they draw while the rest downloads
    if (on) showTabs();                                           // their tabs (Flow) appear now, not after the whole package
    earlyOk();
    const texts = await Promise.all(names.map(n => get(n, "text")));
    names.forEach((n, i) => { files[n] = texts[i]; });
    await Promise.all(warm);
    settling = true;
    try { await Promise.all(runOrdered(js)); } finally { settling = false; }
  }
  function showTabs() {
    for (const t of tools) if (t.nav) addTab(t);
    render();
  }
  // one promise for the whole package: the idle start, a tab click and a tpview event all land here, so the downloads happen once
  async function ensureLoaded(/** @type {boolean} */ low = false) {
    if (!on) return;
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
  /** a tab written in index.html: opened as soon as its tool has registered (an `early` one before the rest of the package), else when the package is in @param {string} id */
  function openLate(id) {
    const all = ensureLoaded();
    const go = () => { if (tabs.has(id)) openView(id); };
    Promise.race([earlyDone, all]).then(() => tabs.has(id) ? go() : all.then(go));
  }
  // Keep the canvas route separate. The guided action does not switch views.
  function guidedFlow() {
    const canvas = document.querySelector('#nav [data-v="flow"]');
    if (!canvas) return;
    const button = /** @type {HTMLButtonElement} */ (canvas.cloneNode(true));
    button.id = "flow-start";
    for (const key of ["v", "tname", "late"]) delete button.dataset[key];
    button.setAttribute("aria-haspopup", "dialog");
    const count = document.createElement("span");
    button.append(count);
    canvas.before(button);
    const caption = document.createElement("span");
    caption.textContent = I18N.t("flow.start.canvas");
    canvas.setAttribute("aria-label", caption.textContent);
    const icon = canvas.querySelector("svg");
    icon?.querySelector("path")?.setAttribute("d", "M2 3h7v6H2zM15 15h7v6h-7zM9 6h9v9M2 15h7v6H2zM9 18h6");
    if (icon) canvas.replaceChildren(icon, caption);
    else canvas.replaceChildren(caption);
    const names = () => {
      const files = typeof E === "undefined" ? [] : /** @type {any[]} */ (E.files || []);
      const rows = typeof ST === "undefined" ? [] : /** @type {any[]} */ (ST.files || []);
      // Data opens only the first trace by default. A checked file still belongs to the batch.
      const selected = new Map(rows.map(r => [r.name, r.use]));
      const names = new Set();
      for (const f of files) {
        if (!f || f.gone || !f.file) continue;
        const name = String(f.file).split("#")[0];
        if (name && (selected.get(name) ?? (f.vis !== false))) names.add(name);
      }
      return [...names];
    };
    let busy = false;
    const refresh = () => {
      const n = names().length;
      count.textContent = " " + n;
      button.disabled = busy || !n;
      button.title = n ? I18N.t("flow.start.review.files.and.run.flow") : I18N.t("flow.start.open.and.select.files.in.data");
    };
    for (const event of ["filelist", "stato:cambiato", "change", "tpview"]) document.addEventListener(event, refresh);
    refresh();
    button.addEventListener("click", async ev => {
      ev.stopImmediatePropagation();
      const selected = names();
      if (busy || !selected.length) return;
      busy = true;
      refresh();
      button.setAttribute("aria-busy", "true");
      try {
        await lazyLoad("flow-button.js", "flow-button-dialog.js", "flow-button-result.js");
        await /** @type {any} */ (reg).guidedFlow(button, selected, ensureLoaded);
      } catch (error) {
        window.alert(String(error));
      } finally {
        busy = false;
        button.removeAttribute("aria-busy");
        refresh();
        button.focus();
      }
    }, true);
  }
  function turnOn() {
    on = true; ensureUi(); guidedFlow();
    if (!canvasEnabled) { dropTabs(); return; }
    // tabs written in index.html that have no section yet (Flow): a click loads the package, then opens the view
    document.querySelectorAll("#nav [data-late]").forEach(b => { const el = /** @type {HTMLElement} */ (b); if (!el.dataset.v || tabs.has(el.dataset.v)) return; el.onclick = () => openLate(/** @type {string} */ (el.dataset.v)); });
    // a click that came before this script ran (first-paint.js keeps it): replayed now, so it is not lost while the page's own scripts load
    const pending = /** @type {any} */ (window).MZLAB_LATE_CLICK; /** @type {any} */ (window).MZLAB_LATE_CLICK = null;
    if (pending) { if (tabs.has(pending)) openView(pending); else openLate(pending); }
    document.addEventListener("tpview", ev => { const v = /** @type {CustomEvent} */ (ev).detail.view; if (!BUILTIN.has(v)) ensureLoaded(); });
    const idle = () => { const run = () => { if (!/** @type {any} */ (window).LEGGERA?.on()) ensureLoaded(true); };      /* Light mode: loaded on first use */ if (typeof requestIdleCallback === "function") requestIdleCallback(run, { timeout: 3000 }); else setTimeout(run, 1000); };
    // without an engine qqReady never comes (plain web folder, failed engine): start anyway after a long delay
    const t0 = Date.now();
    const wait = setInterval(() => { if (window.qqReady || Date.now() - t0 > 15000) { clearInterval(wait); idle(); } }, 200);
  }
  const start = () => {
    if (window.MZLAB_BROWSER || window.MZLAB_DESKTOP) { if (!on) turnOn(); }
    else dropTabs();
  };      // only in the built site and the desktop app (the plain web folder has no static/mzfinder/), unless explicitly disabled
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start); else start();
})();
