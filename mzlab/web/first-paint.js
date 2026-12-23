// @ts-check
// @ts-strict
"use strict";
// The toolbar of the header is part of the first paint: its scripts are read here, in order and before the page is drawn, and barra.js
// draws it as soon as it is loaded (BARRA.primo); carica.js then skips them. Not on a smartphone, which has no toolbar.
const fp = /** @type {any} */ (window);
// Dati is the work area from the first paint, except on the address of another view (#/draw, #/flow, …): applyView takes over with the shell
if (/^#\/(?!data(\/|$))\w/.test(location.hash)) { const vd = document.getElementById("v-data"); if (vd) vd.hidden = true; }
// a tab of the tools (Flow) clicked before tpmine-loader.js has run: kept here and replayed by the loader, so a fast click is not lost
{ const nav = document.getElementById("nav"); if (nav) nav.addEventListener("click", ev => { const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (ev.target).closest("[data-late]")); if (b && !fp.QTOOLS) fp.MZLAB_LATE_CLICK = b.dataset.v || null; }); }
// Files given before the scripts that open them (seconds on a slow network): the browser would leave the page for a dropped file, a click would
// do nothing. They are kept here and drop-unico.js opens them. Not in the desktop app, which has its scripts on disk.
if (!fp.MZLAB_PHONE && !fp.__TAURI__) {
  const early = fp.MZLAB_EARLY = { on: true, drops: /** @type {any[]} */ ([]), demo: false };
  const mine = (/** @type {DragEvent} */ e) => early.on && !!e.dataTransfer && [...e.dataTransfer.types].includes("Files");
  /** «n files waiting» under the drop area, whose Cancel forgets them @param {number} n @param {HTMLInputElement} [input] */
  const wait = (n, input) => { for (; n > 0; n--) fp.AVVIO?.pronto().then((/** @type {boolean} */ ok) => { if (!ok && early.on) { early.drops = []; if (input) input.value = ""; } }); };
  /** @type {const} */ (["dragenter", "dragover"]).forEach(t => addEventListener(t, e => { if (mine(e)) e.preventDefault(); }));
  addEventListener("drop", e => {
    const dt = e.dataTransfer;
    if (!dt || !mine(e)) return;
    e.preventDefault();
    // the store of the drag is empty after the event: files and folder entries are read now
    const items = [...dt.items].filter(i => i.kind === "file").map(i => { const file = i.getAsFile(), entry = i.webkitGetAsEntry?.(); return { kind: "file", getAsFile: () => file, webkitGetAsEntry: () => entry }; });
    early.drops.push({ types: ["Files"], files: [...dt.files], items });
    wait(dt.files.length);
  });
  addEventListener("change", e => { const i = /** @type {HTMLInputElement} */ (e.target); if (early.on && !i.onchange && /^pick/.test(i.id)) wait(i.files?.length || 0, i); });
  addEventListener("click", e => {
    const b = early.on && e.target instanceof Element && /** @type {HTMLElement | null} */ (e.target.closest("#drop, #cartpick, #demobtn"));
    if (!b || b.onclick) return;
    if (b.id === "demobtn") early.demo = true;
    else document.getElementById(b.id === "drop" ? "pick" : "pickdir")?.click();      // the files chosen stay in the input until then
  });
}
if (!fp.MZLAB_PHONE) {
  fp.QQ_FIRST_PAINT = true;
  ["features", "icons-modi", "barra"].forEach(n => document.write('<script src="static/' + n + '.js"><\/script>'));
}

// Disegno: the Ketcher bundle (about 29 MB of script) is what makes the editor late. A direct address (#/draw) starts its frame now, while the
// page scripts are still loading (draw.js adopts it and the "ketcher-ready" message seen here). Any other page has ONE policy: the bundle is
// hinted with low-priority <link rel=prefetch> (never read into memory, so nothing is aborted or copied), once the page has been loaded for
// 3 s and no file is being loaded (UPBUSY of shell.js at 0, event mzlab-index quiet for 3 s), then at an idle moment; skipped with data saving on or when offline.
// The pointer or focus on "Disegno" (shell.js) calls MZLAB_WARM_KETCHER at once. Not on a smartphone, which has no Disegno.
// Opening Disegno then finds the bundle in the HTTP cache.
if (!fp.MZLAB_PHONE) {
  const base = "static/vendor/ketcher/";
  const QUIET = 3000;
  const fr = /** @type {HTMLIFrameElement | null} */ (document.getElementById("kframe"));
  let warmed = false;
  const light = () => !!(/** @type {any} */ (window).LEGGERA && /** @type {any} */ (window).LEGGERA.on());
  const idle = (/** @type {() => void} */ f) => (window.requestIdleCallback || setTimeout)(f);
  const warm = () => {
    if (warmed || navigator.onLine === false) return;
    warmed = true;
    fetch(base + "index.html", { priority: "low" }).then(r => r.text()).then(html => {
      const seen = new Set();
      new DOMParser().parseFromString(html, "text/html").querySelectorAll("script[src], link[rel=stylesheet][href], link[rel=prefetch][href]").forEach(el => {
        const link = document.createElement("link");
        link.rel = "prefetch";
        link.setAttribute("fetchpriority", "low");
        const cors = el.getAttribute("crossorigin");
        if (cors !== null) link.crossOrigin = cors;
        const href = new URL(el.getAttribute("src") || el.getAttribute("href") || "", new URL(base, location.href)).href;
        seen.add(href);
        link.href = href;
        document.head.appendChild(link);
      });
      // Warm dynamically imported chunks (not listed in index.html) after the others, only while idle and no file is loading.
      const busy = () => typeof UPBUSY !== "undefined" && UPBUSY > 0;
      const extra = () => {
        if (navigator.onLine === false) return;
        if (busy()) { setTimeout(extra, 3000); return; }
        fetch("static/ketcher-files.json", { priority: "low" }).then(r => (r.ok ? r.json() : [])).then((/** @type {string[]} */ list) => {
          const rest = (Array.isArray(list) ? list : []).map(p => new URL(p, new URL(base, location.href)).href).filter(u => !seen.has(u));
          const step = (/** @type {number} */ i) => {
            if (i >= rest.length || navigator.onLine === false) return;
            if (busy()) { setTimeout(() => step(i), 3000); return; }
            fetch(rest[i], { priority: "low" }).then(r => r.arrayBuffer()).catch(() => {}).finally(() => idle(() => step(i + 1)));
          };
          step(0);
        }).catch(() => { /* raw checkout without build manifest */ });
      };
      idle(extra);
    }).catch(() => { warmed = false; /* a failed hint changes nothing: the editor loads its own files; the next trigger may retry */ });
  };
  fp.MZLAB_WARM_KETCHER = warm;
  // Ketcher saves its settings with no try/catch: a full or blocked localStorage (QuotaExceededError) would stop its start. Its frame gets a Storage that never throws
  // (what could not be saved lives in memory), in place before the bundle runs; the direct #/draw address starts the frame here, so this runs here too. Idempotent.
  fp.MZLAB_STORAGE_GUARD = (/** @type {any} */ w) => {
  const P = w.Storage && w.Storage.prototype, mem = new WeakMap();
  if (!P || P.mzGuard) return;
  P.mzGuard = true;
  const bag = (/** @type {object} */ s) => { let m = mem.get(s); if (!m) { m = Object.create(null); mem.set(s, m); } return m; };
  const get = P.getItem, set = P.setItem, del = P.removeItem;
  P.getItem = function (/** @type {string} */ k) { const m = bag(this); if (k in m) return m[k]; try { return get.call(this, k); } catch (_) { return null; } };
  P.setItem = function (/** @type {string} */ k, /** @type {unknown} */ v) { try { set.call(this, k, v); delete bag(this)[k]; } catch (_) { bag(this)[k] = String(v); } };
  P.removeItem = function (/** @type {string} */ k) { delete bag(this)[k]; try { del.call(this, k); } catch (_) { /* nothing stored */ } };
  try { void w.localStorage; } catch (_) {          // the property itself throws (storage blocked): an in-memory stand-in
    const m = bag(w), store = { getItem: (/** @type {string} */ k) => (k in m ? m[k] : null), setItem: (/** @type {string} */ k, /** @type {unknown} */ v) => { m[k] = String(v); }, removeItem: (/** @type {string} */ k) => { delete m[k]; }, clear: () => { for (const k of Object.keys(m)) delete m[k]; }, key: (/** @type {number} */ i) => Object.keys(m)[i] || null, get length() { return Object.keys(m).length; } };
    Object.defineProperty(w, "localStorage", { configurable: true, get: () => store });
  }
  };
  // Ketcher focuses its clipboard textarea while it mounts; in a sandboxed frame Chromium reports that without a gesture as a policy violation
  // (console.error). Until the first gesture in the frame that call is skipped (Ketcher focuses it again on the gesture), and while the editor loads it never takes the focus from a control in use. It must be in place before
  // the bundle runs: a direct #/draw address starts the frame here, before draw.js exists, so whoever starts the frame calls this on the frame window.
  fp.MZLAB_FOCUS_GUARD = (/** @type {any} */ w) => {
    const P = w && w.HTMLElement && w.HTMLElement.prototype, orig = P && P.focus;
    if (!orig || orig.mzGuard) return;
    const guarded = /** @this {Element} */ function (/** @type {any} */ o) {
      const ua = w.navigator.userActivation;
      const host = w.frameElement, busy = host && host.ownerDocument.activeElement;      // the editor still loads and a control of the page is in use (a field: what is typed stays there; a button: a dialog just gave it the focus back). The view switch in #nav does not count: who opens Drawing goes to the editor
      if (this.matches(".cliparea,[data-cliparea]") && ((ua && !ua.hasBeenActive) || (host && host.classList.contains("kwait") && busy && busy !== host && !busy.matches("body,#nav *")))) return;
      return orig.call(this, o);
    };
    guarded.mzGuard = true; P.focus = guarded;
  };
  if (/^#\/draw(\/|$)/.test(location.hash) && fr && !fr.getAttribute("src")) {
    warmed = true;
    fr.removeAttribute("loading");
    fr.src = base + "index.html";
    const t0 = Date.now(), iv = setInterval(() => {      // 4 ms polling, as disegno-storage.js: the frame document exists before its deferred bundle runs
      try {
        const w = /** @type {any} */ (fr.contentWindow);
        if (!w || w.ketcher || Date.now() - t0 > 90000) clearInterval(iv);
        else if (w.location.href.includes("ketcher/index.html")) { fp.MZLAB_FOCUS_GUARD(w); fp.MZLAB_STORAGE_GUARD(w); }
      } catch (_) { /* frame being replaced: next tick */ }
    }, 4);
    addEventListener("message", e => { if (e.source === fr.contentWindow && e.data && e.data.type === "ketcher-ready") fp.MZLAB_KETCHER_READY = true; });
  } else {
    const nav = /** @type {any} */ (navigator).connection;
    if (!(nav && nav.saveData)) {
      let loadedAt = 0, lastIndex = 0;
      addEventListener("mzlab-index", () => { lastIndex = Date.now(); });
      // UPBUSY (shell.js): the loads under way. A load tells nothing while the reader downloads: on a slow line the bundle would take the line from it
      const when = () => { if (typeof UPBUSY !== "undefined" && UPBUSY > 0) lastIndex = Date.now(); return Math.max(loadedAt, lastIndex) + QUIET - Date.now(); };
      const attempt = () => {
        const wait = when();
        if (wait > 0) setTimeout(attempt, wait);
        else idle(() => (when() > 0 ? attempt() : light() ? undefined : warm()));      // Light mode (leggera.js): only the pointer on «Disegno» warms it
      };
      addEventListener("load", () => { loadedAt = Date.now(); attempt(); }, { once: true });
    }
  }
}
