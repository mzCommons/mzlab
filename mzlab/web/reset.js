// @ts-strict
// The one clean slate. mzLab keeps what the student loaded (files and their indexes in OPFS, the session and the notebook in IndexedDB, the offline copy of the
// app in the Cache API and the service worker) and the preferences (localStorage) in THIS browser, so a reload - even Cmd/Ctrl+Shift+R, which only skips the HTTP
// cache - brings the files back. This file removes them, by NAME (what the browser lists, never a fixed list: other parts of the program add their own folders and
// databases), and reloads. Variants: "all" (everything, as if the program had never run here: Settings, «Forget everything») and "files" (the files, their indexes and the session; the
// preferences, language, theme and the saved libraries stay); the question of ask() offers «Close the files» and «Restart app» ("restart": "files", then the stored copy of the program goes too). Also "cold" (below) and "engine" (engine-recupera.js: only the app caches and the worker, nothing the user stored). Loaded before the engine (browser.js) so that ?reset=all|files|1 acts before anything is opened.
const RESET = (function () {
  "use strict";
  const sleep = (/** @type {number} */ ms) => new Promise(r => setTimeout(r, ms));
  const wait = (p, ms = 4000) => Promise.race([p, sleep(ms)]).catch(() => {});
  // what the variant "files" leaves in OPFS: the spectral libraries the user saved
  const KEEP_OPFS = ["librerie"];
  const OPFS_MS = 10000;
  const KEEP_IDB = ["mzlab-libs", "mzlab-libdir"];                    // ... and their databases
  const KNOWN_IDB = [NOMI.DB, NOMI.DB_OLD, "mzlab-libs", "mzlab-libdir"];
  // "cold" (the desktop app, first page of a new run): the files and the session like "files", plus the working state kept in localStorage (map, peak and list
  // choices, sidebar layout...); what the user set on purpose stays: language, theme and settings, reading aids, the update notice, library settings, seen hints,
  // and what the user wrote: own contaminant rows and lists, the levels and tags given to features (each under its own series), names. The rest of a run that held files goes to LAST_KEY, for «Reopen last session» (session-last.js)
  const LAST_KEY = "mzlab.last.choices";
  const KEEP_LS = /^((mzlab|qqq)\.(lang|prefs|llm(?:\.consensus)?$|a11y|set\.a11y|upd\.|build\.|reset\.note|lib\.|tour\.|telefono|logo\.|contaminants|lists\.active|tabui\.decisions|tags\.|attributio\.reviewer|fair|last\.choices)|(mzlab|qqq)-(theme|labels))/;
  // sessionStorage: present while this run of the app lives (a reload keeps it, a new start does not)
  const RUN_KEY = NOMI.KEY("run");
  const MODES = { 1: "all", all: "all", files: "files", restart: "restart", cold: "cold", engine: "engine" };
  const modeOf = q => MODES[q] || null;

  // one deadline for the whole OPFS step; the folders go in parallel and each one ends in rep.opfs or rep.errors
  async function opfs(mode, rep) {
    const t0 = performance.now(), limit = /** @type {any} */ (window.QQRESET).opfsMs || OPFS_MS;
    let root, names = /** @type {string[]} */ ([]);
    try {
      root = await navigator.storage.getDirectory();
      for await (const [n] of /** @type {any} */ (root).entries()) names.push(n);
    } catch (e_) { rep.errors.push("opfs: " + ((e_ && /** @type {Lanciato} */ (e_).name) || "error")); return; }
    await Promise.all(names.filter(n => mode === "all" || !KEEP_OPFS.includes(n)).map(async n => {
      // the engine worker of the page we came from may still hold a sync handle for a moment (NoModificationAllowedError): retry until the deadline
      for (;;) {
        try { await root.removeEntry(n, { recursive: true }); rep.opfs.push(n); return; } catch (e_) {
          const nm = (e_ && /** @type {Lanciato} */ (e_).name) || "error";
          if (nm !== "NoModificationAllowedError") { rep.errors.push("opfs " + n + ": " + nm); return; }
        }
        if (performance.now() - t0 >= limit) { rep.errors.push("opfs " + n + ": timeout"); return; }
        await sleep(250);
      }
    }));
  }
  const delDb = name => new Promise(r => { const q = indexedDB.deleteDatabase(name); q.onsuccess = q.onerror = () => r(true); q.onblocked = () => r(false); });
  function clearSpectrumChoices() {
    try {
      const prefix = NOMI.KEY("spectrumPrefs.");
      for (const name of Object.keys(localStorage)) if (name.startsWith(prefix)) localStorage.removeItem(name);
      // Free the space first: a full quota must not prevent the cleanup.
      localStorage.setItem(NOMI.KEY("spectrumEpoch"), crypto.getRandomValues(new Uint32Array(2)).join("-"));
    } catch (_) { /* storage unavailable */ }
  }
  async function idb(mode, rep) {
    // "files" and "cold" keep what the user made in the main database (drawing and notebook, saved lists, molecules): only files, manifest, open-files list and sample roles go (qqq-db.js)
    let keepMain = false;
    // the unconfirmed notebook flush (nb-pendiente.js) is a copy of the whole notebook: the next load would merge its file list back
    if (mode === "files") try { const raw = localStorage.getItem("mzlab.nbpending"), q = raw ? JSON.parse(raw) : null; if (q && typeof q === "object") { ["session", "ui", "sampleCols", "sampleEx", "qcal"].forEach(k => { delete q[k]; }); localStorage.setItem("mzlab.nbpending", JSON.stringify(q)); } } catch (_) { /* none */ }
    if (mode === "files" || mode === "cold") keepMain = !!(await wait(import("./qqq-db.js").then(m => m.clearFilesKeepWork(mode === "cold")).catch(() => false), 5000));
    if (keepMain) rep.idb.push(NOMI.DB + " (files only)");
    let names = KNOWN_IDB.slice();
    try { if (indexedDB.databases) names = [...new Set([...names, ...(await indexedDB.databases()).map(d => /** @type {string} */ (d.name))])]; } catch (e) { /* the fixed names only */ }
    // all databases at once, each with its own short timeout
    await Promise.all(names.filter(n => (mode === "all" || !KEEP_IDB.includes(n)) && !(keepMain && n === NOMI.DB)).map(async n => {
      const ok = await wait(delDb(n), 3000);
      // blocked: another connection is open; the deletion is queued and finishes when the page reloads
      (ok ? rep.idb : rep.blocked).push(n);
    }));
  }
  async function caches_(mode, rep) {
    await Promise.all((await caches.keys()).filter(k => mode === "all" || (mode === "engine" ? k.startsWith(NOMI.CACHE_APP) : k.startsWith(NOMI.CACHE_BIG) || k.startsWith("qqq-big-"))).map(async k => { if (await caches.delete(k)) rep.caches.push(k); }));
  }
  // safety net a little above the deadline: if opfs() itself hangs (a stuck call), say so
  async function opfsGuard(mode, rep) {
    const ms = /** @type {any} */ (window.QQRESET).opfsMs || OPFS_MS;
    if ((await wait(opfs(mode, rep).then(() => true), ms + 4000)) !== true) rep.errors.push("opfs: timeout");
  }
  async function wipe(mode = "all") {
    if (mode === "files") clearSpectrumChoices();
    const rep = { mode, opfs: [], idb: [], blocked: [], caches: [], sw: 0, keys: 0, errors: /** @type {string[]} */ ([]) };
    // the desktop app: the recent files (full paths) and the chosen folders are files of the app, out of the store that ?riparti=1 clears
    const tau = /** @type {any} */ (window).__TAURI__;
    if (mode === "all" && tau) await Promise.all([wait(tau.core.invoke("recent_clear"), 3000), wait(tau.core.invoke("forget_settings"), 3000)]);
    // the engine worker holds sync handles on the files: it must go first
    try { if (window.qqEngineStop) window.qqEngineStop(); } catch (e) { /* no engine */ }
    // OPFS, IndexedDB, caches and the worker registration are independent: they go at the same time, each with its own timeout
    await Promise.all([
      mode !== "engine" && navigator.storage && /** @type {any} */ (navigator.storage).getDirectory ? opfsGuard(mode, rep) : null,
      mode !== "engine" && window.indexedDB ? wait(idb(mode, rep), 12000) : null,
      window.caches ? wait(caches_(mode, rep)) : null,
      (mode === "all" || mode === "engine") && navigator.serviceWorker ? wait((async () => { await Promise.all((await navigator.serviceWorker.getRegistrations()).map(async r => { await r.unregister(); rep.sw++; })); })(), 2500) : null,
    ]);
    if (mode === "engine") { /* the stored copy of the site only: files, notebook and preferences stay (engine-recupera.js) */ }
    else if (mode === "all") {
      try {
        localStorage.clear(); sessionStorage.clear();
      } catch (e) { rep.errors.push("storage"); }
    } else {
      try {
        const sk = NOMI.KEY("session"), held = mode === "cold" && !!localStorage.getItem(sk), last = /** @type {Record<string, string | null>} */ ({});
        try { localStorage.removeItem(sk); } catch (_) {}
        // the manual experiment type is kept per file name (tipo-file.js): files that leave take it with them
        if (mode === "files") try { localStorage.removeItem(NOMI.KEY("filekind")); } catch (_) {}
        if (mode === "cold") {
          const ks = []; for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (k && /^(qqq|mzlab)/i.test(k) && !KEEP_LS.test(k)) ks.push(k); }
          ks.forEach(k => { last[k] = localStorage.getItem(k); localStorage.removeItem(k); }); rep.keys = ks.length;
          if (held) localStorage.setItem(LAST_KEY, JSON.stringify(last));
        }
        sessionStorage.clear();
      } catch (e) { rep.errors.push("storage"); }
    }
    window.QQRESET.last = rep;
    return rep;
  }
  // what the new page's engine must finish (browser.js → lr.reset): "1" everything (all), "cold" the same at the start of the desktop app, where the indexes are kept for the next opening of the same files, "file" what «Files» removes, keeping what it keeps (qqq-db.js RESET_FILES).
  // «Files» needs it when this page could not: a database blocked by another connection, an OPFS folder still held (a sync handle of an index build, a conversion,
  // another tab), or the desktop app, whose files and notebook are in the native store (store.rs), out of this page's reach
  const backstop = (mode, rep) => mode === "cold" ? "cold" : mode !== "files" ? "1" : rep.blocked.length || rep.errors.some(e => /^opfs\b/.test(e)) || window.MZLAB_DESKTOP ? "file" : "";
  // the desktop app: what it would offer to reopen at a later start (the last session and the kept indexes) is forgotten with the files
  async function forgetLast() {
    const tau = /** @type {any} */ (window).__TAURI__;
    if (tau) await wait(tau.core.invoke("session_forget"), 3000);
  }
  // «Restart app» drops the stored copy of the program only when a fresh one can be fetched: offline it is the only one there is (build.json is never cached)
  async function serverAnswers() {
    if (window.MZLAB_DESKTOP) return false;
    try { return (await fetch("static/build.json", { cache: "no-store", signal: AbortSignal.timeout(3000) })).ok; } catch (_) { return false; }
  }
  // wipe, then load the page again from the network without the ?reset parameter; ?riparti (backstop) makes the new engine finish the deletion; ?ripn=<nonce> tells browser.js that this page follows a reset (see isolateOnce)
  async function run(mode, opt = {}) {
    const restart = mode === "restart"; if (restart) mode = "files";
    if (mode === "files") await forgetLast();
    // "files" keeps the notebook (drawing...): its last change is saved first, because from here on the page may not save any more (explore.js nbSave)
    if (mode === "files" && typeof nbSave === "function") await wait(Promise.resolve(nbSave(true)), 3000);
    window.QQ_RESETTING = true;
    const msg = document.getElementById("ldmsg"); if (msg && window.I18N) msg.textContent = I18N.t("reset.busy");
    // «Files» and «all» in the desktop app are the same run: the wipe empties sessionStorage, and without the mark the reloaded page would be a new run, whose cold
    // start replaces ?riparti: «Delete everything» then kept the files, the drawing and the indexes as the last session
    let inRun = false; try { inRun = !!sessionStorage.getItem(RUN_KEY); } catch (e) { /* none */ }
    let rep;
    try { rep = await wipe(mode); if (restart && await serverAnswers()) await wipe("engine"); } catch (e) { window.QQ_RESETTING = false; throw e; }
    if (opt.mark || ((mode === "files" || mode === "all") && inRun)) { try { sessionStorage.setItem(RUN_KEY, "1"); } catch (e) { /* none */ } }
    if (opt.reload === false) return rep;
    // ?reset= acts while the scripts of the page still load: leaving now cuts some, and Safari then runs the next ones without them
    if (window.scriptsListed) await wait(window.scriptsListed, 5000);
    const u = new URL(location.href); if (mode === "all") { u.search = "?riparti=1&ripn=" + Date.now().toString(36); u.hash = ""; } else if (mode === "engine") { u.searchParams.delete("reset"); u.searchParams.set("ripn", Date.now().toString(36)); } else { u.searchParams.delete("reset"); u.searchParams.delete("riparti"); const back = backstop(mode, rep) || (restart ? "file" : ""); if (back) u.searchParams.set("riparti", back); if (restart) u.searchParams.set("ripn", Date.now().toString(36)); }
    // the same address (a "#/data" hash and no parameter to drop) would only be a same-page jump: reload for real
    if (u.href === location.href) location.reload(); else location.replace(u.href);
    return rep;
  }

  // ---- «Start new session» (header button): a short question, «Close the files» or «Restart app», and a close X (Esc too)
  function ask() {
    const T = (k, o) => I18N.t(k, o), btn = (m, cls, lab, tip) => `<button type="button" class="rs-big ${cls}" data-reset="${m}" title="${tip}"><b>${lab}</b></button>`;
    document.getElementById("resetdlg")?.remove();
    const d = document.createElement("dialog"); d.id = "resetdlg"; d.setAttribute("aria-labelledby", "rs-t");
    d.innerHTML = `<h2 id="rs-t">${T("reset.title")}</h2>${btn("files", "rs-blue", T("reset.files.btn"), T("reset.files.tip"))}${btn("restart", "rs-plain", T("reset.restart.btn"), T("reset.restart.tip"))}<button type="button" class="x rs-x" data-reset="" aria-label="${T("reset.close")}" title="${T("reset.close")}">&times;</button>`;
    document.body.appendChild(d);
    d.addEventListener("click", e => { const b = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("button[data-reset]")); if (!b) return; if (!b.dataset.reset) { d.close(); return; }
      // «Close the files» on the site is «Remove all files» (lista-file.js): the same function, in this page, with Undo. The app takes the ?reset=files route (wipe and
      // reload): its store forgets a file only there, and a file removed in the page came back as the last session when the app was closed
      if (b.dataset.reset === "files" && !window.MZLAB_DESKTOP && typeof removeAllFiles === "function") {
        d.close(); clearSpectrumChoices();
        if (typeof NBP !== "undefined") NBP.adoptEpoch();
        // a loading under way stops first: its other files would arrive in the new session
        if (LOADS.size) { cancelLoads(); idle().then(() => removeAllFiles()); } else removeAllFiles();
        return;
      }
      d.querySelectorAll("button").forEach(x => { x.disabled = true; }); run(b.dataset.reset); });
    d.addEventListener("close", () => d.remove());
    d.showModal(); /** @type {HTMLElement | null} */ (d.querySelector(".rs-x"))?.focus();
  }
  // ---- once: «the files stay in the browser» (off: no popup)
  function remind() {
  }
  // the desktop app calls this once at start (desktop-shim.js): the first page of a new run starts clean; a reload of the page in the same run keeps everything.
  // Without sessionStorage nothing is reset (it could never be told apart from a reload).
  function cold() {
    try {
      if (sessionStorage.getItem(RUN_KEY)) return false;
      sessionStorage.setItem(RUN_KEY, "1");               // probe: a storage that refuses writes is never treated as a new run
      sessionStorage.removeItem(RUN_KEY);
    } catch (e) { return false; }
    run("cold", { mark: true });
    return true;
  }

  // ---- start guard (browser version only): a start that does not end must never leave a dead page. This file loads first, so the guard works even when later
  // scripts are lost or stuck. After GUARD_MS (?guardia=<ms> in tests) without AVVIO ready or failed it shows a bar with the reason and the two ways out; the bar
  // goes by itself when the start ends. The reason names a stored-data lock that another tab or window holds while this page waits for it (navigator.locks.query).
  const GUARD_MS = +(new URLSearchParams(location.search).get("guardia") || 0) || 20000;
  const tr = (/** @type {string} */ k, /** @type {string} */ d) => { try { const s = window.I18N && window.I18N.t(k); return s && s !== k ? s : d; } catch (_) { return d; } };
  /** Names of the `mzlab-*` locks this page waits for while another client holds them (the per-session locks of open files are held on purpose and never waited for). */
  async function lockBlockers() {
    try {
      const q = await navigator.locks.query(), held = new Set((q.held || []).map(l => l.name));
      return [...new Set((q.pending || []).map(l => l.name).filter(n => n && /^mzlab-/.test(n) && held.has(n)))];
    } catch (_) { return []; }
  }
  async function guard() {
    const A = /** @type {any} */ (window).AVVIO, over = () => !!A && (A.stato === "ready" || A.stato === "failed");
    if (over() || window.QQ_RESETTING || !window.MZLAB_BROWSER || window.MZLAB_PHONE || !document.body || document.getElementById("avvio-guardia")) return;
    const names = await lockBlockers();
    if (names.length) console.warn("[mzLab] the start waits for a lock another tab holds:", names.join(", "));
    const bar = document.createElement("div"); bar.id = "avvio-guardia"; bar.setAttribute("role", "alert");
    bar.style.cssText = "position:fixed;left:0;right:0;top:0;z-index:9500;display:flex;flex-wrap:wrap;align-items:center;gap:10px;padding:8px 14px;background:var(--panel,#fff);color:var(--ink,#25282c);border-bottom:2px solid var(--bad,#b3261e);font:14px system-ui,sans-serif";
    const msg = document.createElement("span"); msg.style.cssText = "flex:1 1 320px";
    msg.textContent = names.length ? tr("reset.guard.lock", "Another mzLab tab or window is holding the saved data. Close the other mzLab tabs: this one carries on by itself.") : tr("reset.guard.slow", "mzLab is taking longer than usual to start. Something stored in this browser may be old or broken.");
    msg.append(" ", tr("reset.guard.note", "«Forget everything» also deletes the files and molecules saved in this browser."));
    const btn = (/** @type {string} */ mode, /** @type {string} */ lab) => { const b = document.createElement("button"); b.type = "button"; b.textContent = lab; b.dataset.guard = mode; b.style.cssText = "min-height:28px;min-width:24px;cursor:pointer";
      b.onclick = () => { bar.querySelectorAll("button").forEach(x => { /** @type {HTMLButtonElement} */ (x).disabled = true; }); run(mode); }; return b; };
    bar.append(msg, btn("engine", tr("reset.guard.engine", "Refresh the app copy")), btn("all", tr("reset.guard.all", "Forget everything")));
    document.body.appendChild(bar);
    const t = setInterval(() => { if (over()) { clearInterval(t); bar.remove(); } }, 1000);
  }
  if (typeof window.setTimeout === "function" && typeof document !== "undefined") { const t = /** @type {any} */ (setTimeout(guard, GUARD_MS)); if (t && t.unref) t.unref(); }
  // the full erase, from the settings: asks first
  async function forgetAll() {
    if (await yesno(I18N.t(window.MZLAB_DESKTOP ? "reset.all.askApp" : "reset.all.ask"))) await run("all");
  }
  window.QQRESET = { wipe, run, ask, forgetAll, remind, modeOf, cold, guard, last: null, opfsMs: OPFS_MS };
  window.MZRESET = window.QQRESET;

  // ?reset=1 | all | files: acts at once (the engine of browser.js does not start while this runs)
  const q = modeOf(new URLSearchParams(location.search).get("reset"));
  if (q) { window.QQ_RESETTING = true; run(q); }
  return window.QQRESET;
})();
