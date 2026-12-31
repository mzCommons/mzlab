// @ts-strict
// Script loader of the page (replaces document.write): puts the Dati scripts in the page in the order of the list, as classic scripts that
// run in sequence (async=false); then the page shell (shell.js); then the ES modules (the leaves nobody calls by name), as before.
// loadScript(name) loads a script once and returns a Promise: for the tools that can wait for their first use.
(function () {
  // the real height of the header before the first paint (shell.js keeps it up to date later): the lists sized with --hh do not move when the shell arrives
// the header height is a whole number of pixels (min-height), as --hh: a fractional height (larger text) made the panels below it start a fraction apart
  { var hd = document.querySelector("header"); if (hd) { var h = Math.ceil(hd.getBoundingClientRect().height); hd.style.minHeight = h + "px"; document.documentElement.style.setProperty("--hh", h + "px"); } }
  var L = ["m:capacita.js","m:errori.js","stato.js","apertura-area.js","area-lavoro.js","drop-unico.js","tipo-file.js","avvio-progressivo.js","html-sicuro.js","file-sicuri.js","esperimenti.js","azioni-icone.js","azioni.js","azioni-tasti.js","azioni-barra.js","azioni-esc.js","dialog-comune.js","suggerimenti.js","features.js","icons-modi.js","modi.js","ordine.js","campi.js","ruoli-carica.js","ruoli-celle.js","progresso.js","conversione.js","nativo.js","diagnosi.js","m:lettori-famiglie.js","m:lettori-modulo.js","m:valida-mzml.js","cartella-carica.js","agilent-d.js","waters-raw.js","chrom-primo.js","commands.js","cache-dati.js","nb-pendiente.js","place.js","file-index.js","explore.js","sfumature.js","lista-file.js","hidden-panels.js","lista-file-menu.js","open-now.js","upload-rows.js","layout.js","fondo.js","fondo-spettro.js","mappa-vicino.js","mappa-margini.js","mappa-cursore.js","pannelli.js","panel-header.js","panel-names.js","xic-bordi.js","panels-undo.js","arrange.js","legende.js","numeri.js","scala-valore.js","smooth-punti.js","panel-kind.js","esempi-tip.js","grafici.js","fondo-piatto.js","fondo-poly.js","fondo-chip.js","picchi.js","history.js","asse.js","eventi.js","calc-box.js","uv-azioni.js","hr.js","composizione-voci.js","elementare.js","visualizza.js","dda.js","calcola.js","calc-addotti-html.js","calc-addotti.js","perdite.js","liste.js","calc-qui.js","calc-qui-html.js","calc-qui-ui.js","scroll.js","spettro-righello.js","spettro.js","mirino.js","mappa-render.js","mappa-dati.js","mappa-caldo.js","mappa-tabella.js","mappa.js","m:sottrazione.js","provenienza.js","tabs.js","banco.js","tema-morbido.js","impostazioni-comp.js","settings.js","predefinito.js","livelli-1.js","livelli.js","libreria.js","qaqc.js","stat.js","samples-doc.js","samples.js","samples-table.js","profilo.js","tabella.js","bianco.js","riferimento.js","kmd-calc.js","rapporto.js","m:workflow.js","m:gradiente.js","m:tdati.js","m:tdati-pannelli.js","m:registro-serie.js","m:fair-azioni.js","m:amdis-azione.js","m:qualita.js","m:etichette-picchi.js","m:area-copia.js","tables.js","calc-qui-pannello.js","barra.js","m:toolbar-groups.js","help.js","m:transizioni.js","m:titoli.js","m:barra-spettro.js","m:spettro-righe.js","m:xic-spettro.js","m:tabella-picchi.js","m:peak-info.js","xic-lente-disegno.js","m:canali.js","m:sim-ui.js","m:zoom-reset.js","m:menu-sotto.js","molui.js","tpmine-loader.js"];
  // nothing of these is needed for the first screen: asked for when the list has run (not counted in the start-up weight)
  var LATER = ["m:closable.js", "tooltip.js", "touch.js", "cartella-puntata.js"];
  var done = {}, booted = false;
  // resolves when every script of the list has run or failed: the first session is drawn after it (init in shell.js), as drawing calls the modules by name
  var listed = function () {};
  window.scriptsListed = new Promise(function (ok) { listed = function () { ok(undefined); }; });
  /** @type {(() => void)[] | null} */
  var late = null;
  if (window.NOMI) done["nomi.js"] = Promise.resolve("nomi.js");
  if (window.AVVIO) done["avvio-progressivo.js"] = Promise.resolve("avvio-progressivo.js");
  if (window.BARRA) ["features.js", "icons-modi.js", "barra.js"].forEach(function (f) { done[f] = Promise.resolve(f); });   // read by first-paint.js
  // Firefox and Safari fire onerror for the scripts a reload cuts (after beforeunload): not a failure of the page that is left
  var leaving = -1e9;
  if (window.addEventListener) window.addEventListener("beforeunload", function () { leaving = performance.now(); });
  /** The <script> of the file `f`: resolves once it has run, rejects when it did not load.
   * @param {string} f @param {boolean} mod @returns {Promise<string>} */
  function tag(f, mod) {
    return new Promise(function (ok, ko) {
      var s = document.createElement("script");
      if (mod) s.type = "module";
      // after start-up a loadScript(n) runs as soon as it arrives, ahead of tools waiting idle: in order (async=false) it queued behind every lazy script asked for before it
      s.async = booted;
      if (booted) s.fetchPriority = "high";
      s.src = "static/" + f;
      s.onload = function () { ok(f); };
      // a failed script is forgotten, so a later loadScript(n) tries again
      s.onerror = function () { delete done[f]; if (s.parentNode) s.parentNode.removeChild(s); var no = function () { ko(new Error("script not loaded: " + f)); }; if (performance.now() - leaving < 3000) setTimeout(no, 3000); else no(); };
      document.body.appendChild(s);
    });
  }
  /** @param {string} n */
  function file(n) { return n.slice(0, 2) === "m:" ? n.slice(2) : n; }
  // On a slow network a click whose script is not in yet must not look dead: «Loading…» after 0.8 s, again while it lasts; an open window has its own words.
  var acted = -1e9;
  ["click", "keydown"].forEach(function (e) { document.addEventListener(e, function () { acted = performance.now(); }, true); });
  window.sayLoading = function (job) {
    var tm = setInterval(function () {
      var word = window.I18N.t("inf.loading"), shown = Array.from(document.querySelectorAll(".toast-msg")).some(function (m) { return m.textContent === word; });
      if (window.toast && !shown && !document.querySelector("dialog[open]:not([data-page])")) window.toast(word);
    }, 800), end = function () { clearInterval(tm); };
    job.then(end, end); return job;
  };
  /** @param {string} n */
  function add(n) {
    var had = done[file(n)], job = had || start(n);
    return !had && performance.now() - acted < 100 ? window.sayLoading(job) : job;      // asked by the user, not by the page
  }
  /** @param {string} n */
  function start(n) {
    var f = file(n);
    // asked while a pack run is on (below): the tag goes in after the tags of the list, where it would have queued
    if (late) { var q = late; return done[f] = new Promise(function (ok, ko) { q.push(function () { tag(f, f !== n).then(ok, ko); }); }); }
    return done[f] = tag(f, f !== n);
  }
  window.loadScript = function (n) { return add(n); };
  // «Da dove viene questo ione?» (origine.js) is read on its first use: the module puts the real openOrigin in place of this one
  window.openOrigin = function (a) { return add("m:origine.js").then(function () { return window.openOrigin(a); }); };
  // Tools loaded on first use, not in L (docs/agenti/startup.md): the download helpers and the command palette (Ctrl/Cmd+K) here, the
  // periodic table in tables.js, the MSn infusion tools in TIPOF.infusione (tipo-file.js). A stub waits for the script, which then replaces it.
  ["dlx", "dlc"].forEach(function (g) { window[g] = function () { var a = arguments; return add("xlsx.js").then(function () { return window[g].apply(null, a); }); }; });
  var opening = false;
  document.addEventListener("keydown", function (e) {
    if (window.PALETTE || opening || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || (e.key !== "k" && e.key !== "K")) return;
    if (document.documentElement.classList.contains("phone") || document.querySelector("dialog:modal")) return;
    e.preventDefault(); opening = true;
    // keys typed while the script loads are kept and replayed into the box, so the first Ctrl/Cmd+K loses nothing; a key aimed at another field is left alone
    var typed = [], keep = function (k) {
      var t = /** @type {HTMLElement | null} */ (k.target); if (t && t.closest && t.closest("input, textarea, select, [contenteditable]")) return;
      if (k.ctrlKey || k.metaKey || k.altKey || document.querySelector("dialog:modal")) return;
      if (k.key.length === 1 || k.key === "Backspace" || k.key === "Enter") { k.preventDefault(); k.stopPropagation(); typed.push(k.key); }
    };
    var replay = function (/** @type {number} */ left) {
      var found = /** @type {HTMLInputElement | null} */ (document.getElementById("pal-in"));
      if (!found) { if (left > 0) setTimeout(function () { replay(left - 1); }, 50); else console.error("palette: box not found, " + typed.length + " keys dropped"); return; }
      var box = found;
      typed.forEach(function (k) {
        if (k === "Enter") box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
        else { box.value = k === "Backspace" ? box.value.slice(0, -1) : box.value + k; box.dispatchEvent(new Event("input", { bubbles: true })); }
      });
    };
    document.addEventListener("keydown", keep, true);
    add("paletta.js").then(function () { return window.PALETTE.open(); }).then(function () {
      document.removeEventListener("keydown", keep, true); if (window.PALETTE.isOpen) replay(1);
    }).catch(function (x) { console.error(x); }).then(function () { document.removeEventListener("keydown", keep, true); opening = false; });
  }, true);
  // a smartphone gets only the card: no Dati, Disegno or shell
  // the rest of the catalog first (i18n.js awaitRest): every script after it finds all its texts; a failed read is tried once more
  var R = window.I18N && window.I18N.rest;
  // (the second try is a tag at once, also during a pack run, which waits for it)
  var lang = R ? add(R).catch(function () { return done[R] = tag(R, false); }).catch(log) : Promise.resolve();
  if (window.MZLAB_PHONE) { add("telefono-scheda.js"); return; }
  // EGGS (eggs.js, on screen only): loaded at the first ↑ (start of the Konami code) or on 1 April (axis title)
  var eggKey = function (/** @type {KeyboardEvent} */ e) { if (e.key === "ArrowUp") { document.removeEventListener("keydown", eggKey, true); add("m:eggs.js").catch(log); } };
  document.addEventListener("keydown", eggKey, true);
  if (new Date().getMonth() === 3 && new Date().getDate() === 1) add("m:eggs.js").catch(log);
  var classic = L.filter(function (n) { return n.slice(0, 2) !== "m:"; });
  var modules = L.filter(function (n) { return n.slice(0, 2) === "m:"; });
  // the ?perf meter (perf.js) is read only with ?perf in the address; without it Ctrl+Alt+P asks for the reload that turns it on
  if (new URLSearchParams(location.search).has("perf")) modules.push("m:perf.js");
  else document.addEventListener("keydown", function (e) {
    if (!e.ctrlKey || !e.altKey || e.metaKey || (e.key !== "p" && e.key !== "P" && e.code !== "KeyP")) return;
    e.preventDefault(); var u = new URL(location.href); u.searchParams.set("perf", "1"); location.href = u.href;
  });
  // ?open=LINK: the «Open link» window opens with the link in its field (public-link.js)
  if (new URLSearchParams(location.search).get("open")) modules.push("m:public-link.js");
  if (window.MZLAB_DESKTOP) classic.push("aggiorna.js");   // the updater of the desktop app: in a browser it has nothing to do
  var rest = classic.concat(["upload-helpers.js","shell.js"], modules);
  var i = 0, all = [], release = function () {};
  // a script waiting for its turn in a pack run (below) already has its promise in `done`, as when every tag went in at once: [resolve, reject]
  /** @type {Record<string, [(f: string) => void, (e: any) => void]>} */
  var turn = {};
  /** @param {any} e */
  function log(e) { console.error(e); }
  /** The tag of a script of the list. @param {string} n */
  function put(n) {
    var f = file(n), t = turn[f], p = done[f];
    if (!t) return p || (done[f] = tag(f, f !== n));
    delete turn[f];
    tag(f, f !== n).then(t[0], t[1]);
    return p;
  }
  // the tags go in by slices of 48 with a yield between them: all ~170 in one task were a 110-180 ms long task at CPU x4 (each insertion starts
  // its fetch); async=false keeps the run order across slices, and no loadScript(n) call names a script of L, so none can jump the queue
  function go() {
    rest.slice(i, i += 48).forEach(function (n) { all.push(put(n).catch(log)); });
    release();
    if (i < rest.length) { setTimeout(go, 0); return; }
    Promise.all(all).then(function () { booted = true; listed(); LATER.forEach(function (n) { add(n).catch(log); }); });
    var q = late; late = null;
    if (q) q.forEach(function (fn) { fn(); });
  }
  // Start-up packs (built site only, tools/startup_packs.py; startup.md): the classic scripts of the list arrive in a few JSON files and each
  // runs as its own inline <script>, in the order of the list and one task each, so nothing changes for the script (own strict mode, own
  // errors, microtasks done before the next one). The page's CSP names the SHA-256 of each text, and a pack is named after its content: a
  // page gets the packs of its own build or, on any failure, the files one by one as above. A script that depends on its own address stays
  // a file. Not in the desktop app (its own CSP has no such hashes) and not where the probe does not run.
  /** True when the page may run the packs; the load event of the page is then held until `release()`. */
  function hold() {
    var probe = document.createElement("script");
    probe.text = 'document.currentScript.title="1"'; document.head.appendChild(probe); document.head.removeChild(probe);
    if (probe.title !== "1") return false;
    // fetch() and inline scripts do not hold the page's load event as <script src> tags do, and code listens to it after start-up: an inner
    // frame with an open document holds it (HTML: an iframe with an active parser delays the load event of its document) until the tags of
    // the rest of the list are in
    var frame = document.createElement("iframe");
    frame.hidden = true; document.head.appendChild(frame);
    var inner = frame.contentDocument;
    if (inner) inner.open();
    release = function () { release = function () {}; try { if (inner) inner.close(); } catch (_) { /* gone with its frame */ } if (frame.parentNode) frame.parentNode.removeChild(frame); };
    if (inner && inner.readyState === "loading") return true;
    release();
    return false;
  }
  /** @param {string[]} ids */
  function run(ids) {
    late = [];
    rest.forEach(function (n) { var f = file(n); if (!done[f]) { done[f] = new Promise(function (ok, ko) { turn[f] = [ok, ko]; }); } });
    // the classic scripts the packs leave as files (they depend on their own address) are fetched now, as when every tag went in at once:
    // each is then ready when its turn comes
    var kept = document.querySelector('meta[name="mzlab-startup-files"]');
    (kept ? (kept.getAttribute("content") || "").split(" ") : []).forEach(function (f) {
      if (!turn[f] || !/^[\w.-]+\.js$/.test(f)) return;
      var l = document.createElement("link");
      l.rel = "preload"; l.as = "script"; l.href = "static/" + f; document.head.appendChild(l);
    });
    /** @type {Record<string, string>} */
    var text = {};
    var last = -1, port = new MessageChannel(), over = false;
    // the packs are left: the list goes on as files from the first script that has not had its turn
    var files = function () {
      if (over) return;
      over = true; port.port1.close(); text = {};
      for (i = 0; i < rest.length && !turn[file(rest[i])]; i++);
      go();
    };
    // one script per task (a message, not a timer: timers slow down in a background tab); a script of the list that is not in a pack and has
    // packed ones after it is read as a file and waited for, to keep the order
    var step = function () {
      if (over) return;
      try {
        for (; i <= last; i++) {
          var n = rest[i], f = file(n), t = turn[f];
          if (!t) continue;
          if (f !== n || text[f] === undefined) { i++; var w = put(n).catch(log); all.push(w); w.then(step); return; }
          var s = document.createElement("script");
          s.text = text[f];
          i++; delete turn[f];
          document.body.appendChild(s);
          t[0](f);
          port.port2.postMessage(0);
          return;
        }
      } catch (e) { log(e); }
      files();
    };
    port.port1.onmessage = step;
    Promise.all(ids.map(function (h) {
      return fetch("static/startup-pack-" + h + ".json").then(function (r) { if (!r.ok) throw new Error("start-up pack " + h + ": HTTP " + r.status); return r.json(); });
    })).then(function (packs) {
      packs.forEach(function (/** @type {[string, string][]} */ pack) { pack.forEach(function (e) { text[e[0]] = e[1]; }); });
      rest.forEach(function (n, j) { if (turn[n] && text[n] !== undefined) last = j; });
      lang.then(step);
    }).catch(function (e) { console.info("[mzLab] start-up packs not used, the scripts load one by one:", e); files(); });
  }
  var meta = document.querySelector('meta[name="mzlab-startup-packs"]');
  var ids = meta && !window.__TAURI__ ? (meta.getAttribute("content") || "").split(" ").filter(function (h) { return /^[0-9a-f]{16}$/.test(h); }) : [];
  if (ids.length && hold()) run(ids); else go();
})();
