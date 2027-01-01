// @ts-strict
// @ts-noany
"use strict";
// Body of the library code (libreria.js keeps the stub): the worker supervisor, the folder of the libraries, the «Librerie» window, the downloads
// and the low-resolution search window. Loaded by loadScript() on the first use of LIB; window.LIBCORE(S) is called once with the synchronous helpers of the stub.
window.LIBCORE = (/** @type {Bag} */ S) => {
  const { queryOf, profOf, mirror, whatIs } = S;
  // Supervisor: if the worker dies (a trap of the WebAssembly engine, a lost memory) or the engine does not start, the worker is replaced and the request is tried once more.
  // If that fails too, the call ends with an error that names the cause (the next action starts a new worker: that is the retry). There is no second, JavaScript engine.
  let /** @type {Worker | null} */ worker = null, seq = 0, /** @type {number[]} */ restarts = []; const pend = new Map();
  const say = (/** @type {string} */ key, /** @type {Bag} */ params = {}) => { try { if (typeof toast === "function") toast(I18N.t(key, params)); } catch (e) { /* no page */ } };
  function w() {
    if (worker) return worker;
    const me = worker = new Worker("static/libreria-worker.js");
    me.onmessage = e => {
      const m = e.data; if (m.type === "swept") { try { console.warn("libraries: removed leftovers of an interrupted import:", m.files.map((/** @type {{ name: string, bytes: number }} */ f) => f.name + " (" + f.bytes + " B)").join(", ")); } catch (e2) { /* no console */ } return; }
      const r = pend.get(m.reqId); if (!r) return;
      if (m.type === "progress") { r.prog && r.prog(m); return; }
      pend.delete(m.reqId); if (m.type === "error") { const er = I18N.err(m); er.fatal = !!m.fatal; r.no(er); } else r.ok(m);
    };
    me.onerror = e => { if (worker !== me) return; const er = new Error(I18N.t("lib.err.worker", { message: e.message || "error" })); /** @type {any} */ (er).fatal = true; pend.forEach(r => r.no(er)); pend.clear(); me.terminate(); worker = null; };
    // the engine's .wasm exists only in the built site (window.MZLAB_BROWSER, browser.js) and in the app
    // phone or tablet as the page sees it (the rule of rust-budget.js device()): the worker cannot see the touch points of an iPad with the Mac user agent
    const n = /** @type {any} */ (navigator), small = !!(/** @type {any} */ (window).MZLAB_PHONE) || /iPad|iPhone|iPod|Android/i.test(n.userAgent || "") || (n.platform === "MacIntel" && n.maxTouchPoints > 1);
    me.postMessage({ cmd: "config", reqId: 0, small, wasm: !!(window.MZLAB_BROWSER || window.MZLAB_DESKTOP) });
    // the folder of the libraries (chosen before the first call: call1 waits for folderStart)
    me.postMessage({ cmd: "folder", reqId: 0, ...folderMsg });
    return me;
  }
  function restart() {
    if (worker) { try { worker.terminate(); } catch (e) { /* gone */ } worker = null; }
    const er = new Error("restarted"); pend.forEach(r => r.no(er)); pend.clear();
    const now = Date.now(); restarts = restarts.filter(t => now - t < 60000); restarts.push(now);
    say("lib.err.restarted");
  }
  /** @param {string} cmd @param {Bag} [payload] @param {(m: Bag) => void} [prog] */ const call1 = async (cmd, payload = {}, prog) => { await folderStart(); return call2(cmd, payload, prog); };
  /** @param {string} cmd @param {Bag} [payload] @param {(m: Bag) => void} [prog] */ const call2 = (cmd, payload = {}, prog) => new Promise((ok, no) => { const reqId = ++seq; pend.set(reqId, { ok, no, prog }); try { w().postMessage({ cmd, reqId, ...payload }); } catch (e) { pend.delete(reqId); no(e); } });
  // a dead worker or an engine that did not start: one new worker and one more try; a second failure names the cause (also logged for Diagnostics) and the next call starts afresh
  const engineDown = (/** @type {Lanciato} */ e) => !!e && (!!e.fatal || e.key === "lib.err.needWasm");
  const CHANGES = new Set(["add", "remove", "download"]);
  /** @param {string} cmd @param {Bag} [payload] @param {(m: Bag) => void} [prog] */ const call = async (cmd, payload = {}, prog) => {
    try { const r = await call1(cmd, payload, prog); if (CHANGES.has(cmd)) dispatchEvent(new Event("mzlab-libs")); return r; }      // the spectrum headers ask again (spettro-ident.js)
    catch (e_) {
      const e = /** @type {Lanciato} */ (e_); if (!engineDown(e)) throw e;
      restart();
      try { return await call1(cmd, payload, prog); }
      catch (e2_) {
        const e2 = /** @type {Lanciato} */ (e2_); if (!engineDown(e2)) throw e2;
        if (worker) { try { worker.terminate(); } catch (e3) { /* gone */ } worker = null; }
        const detail = String(e2.params && e2.params.detail || e2.message || "");
        try { console.error("library engine:", typeof DIAG !== "undefined" ? DIAG.pulisci(detail, 200) : detail); } catch (e3) { /* no console */ }
        say("lib.err.engineStopped", { detail });
        throw Object.assign(new Error(I18N.t("lib.err.engineStopped", { detail })), { key: "lib.err.engineStopped", params: { detail } });
      }
    }
  };
  // for the tests: which engine answers, and a way to kill it
  const engine = { info: () => call1("engine"), async crash() { try { await call1("crash"); } catch (e_) { const e = /** @type {Lanciato} */ (e_); if (e && e.fatal) restart(); else throw e; } } };
  const EHt = (/** @type {unknown} */ t) => (typeof EH === "function" ? EH(t) : String(t).replace(/[&<>"]/g, c => (/** @type {Record<string, string>} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }))[c] || c));
  const fmtN = (/** @type {number | string} */ n) => I18N.num(+n);
  const dlgCss = `<style>#libdlg,#libres{max-width:min(1100px,96vw);width:min(1100px,96vw)}#libdlg{width:min(1080px,96vw)}#libdlg .lib-sum{font-size:calc(15px*var(--tz,1));font-weight:600;margin:0 0 4px}#libdlg .lib-sum+p{margin:0}#libdlg p.lib-sum.muted{font-weight:600}#libdlg .lib-now{margin-bottom:10px}#libdlg #lib-list td:first-child,#libdlg #lib-st{white-space:normal;overflow-wrap:anywhere}#libdlg .lib-row{margin:6px 0}#libdlg .lib-row:empty{display:none}#libdlg .lib-add{display:flex;flex-wrap:wrap;gap:8px;margin:8px 0;padding:6px;border-radius:6px}#libdlg .drop.over{outline:2px dashed var(--accent);background:var(--sel)}#libdlg .lib-more{border-top:1px solid var(--line);padding:6px 0}#libdlg .lib-more>summary{cursor:pointer;font-weight:600;min-height:24px;display:list-item}#libdlg .lib-more>summary span{font-weight:400}#libdlg #lib-space{margin-inline-start:8px}#libdlg .lib-more fieldset{border:0;margin:0;padding:0}#libdlg #lib-reg>legend,#libdlg #lib-cont>legend{display:none}#libdlg #lib-cont{min-width:0}#libdlg #lib-cont .liste-panel{padding:0;height:auto;overflow:visible}#libdlg #lst-table-wrap{max-height:max(14rem,calc(80vh - 24rem))}
    #libdlg table,#libres table{border-collapse:collapse;width:100%}#libdlg td,#libdlg th,#libres td,#libres th{padding:3px 8px;border-bottom:1px solid var(--line);text-align:left;font-size:calc(12px*var(--tz,1))}#libres td.num,#libres th.num,#libdlg td.num,#libdlg th.num{text-align:right;font-variant-numeric:tabular-nums}
    #libres tr.row{display:table-row;cursor:pointer}#libres tr.row.sel{background:var(--sel)}#libres tr.row:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}#libres tr.row:hover{background:var(--sel)}#libres .qbar{display:flex;gap:12px;flex-wrap:wrap;align-items:center;margin:6px 0}#libres .qbar input{width:90px}#libres canvas{width:100%;height:300px;display:block;border:1px solid var(--line);border-radius:6px;margin-top:8px}
    #libres .tbl{max-height:260px;overflow:auto;border:1px solid var(--line);border-radius:6px}#libdlg .err{color:var(--bad)}#libdlg progress{width:100%}#libdlg .sbadge{border:1px solid currentColor;border-radius:10px;padding:1px 8px;font-size:calc(11px*var(--tz,1));white-space:nowrap}#libdlg .st-ok{color:var(--ok)}#libdlg .st-warn{color:var(--warn)}#libdlg .st-bad{color:var(--bad)}#libdlg fieldset{border:1px solid var(--line);border-radius:8px;margin:8px 0}
    #libdlg [hidden]{display:none!important}#libdlg{scroll-padding-bottom:64px}
    #libdlg #lib-avail-run{position:sticky;z-index:1;display:flex;flex-wrap:wrap;gap:6px 12px;align-items:center;background:var(--panel);margin-bottom:-14px;padding-bottom:14px;bottom:-14px}      /* the download in progress: always in view, whatever row it was started from */
    #libdlg #lib-avail-st{flex:1 1 260px;min-width:0}
    #libdlg .lib-tabs{display:flex;gap:clamp(8px,2vw,24px);overflow:auto;border-bottom:1px solid var(--line);margin:8px 0 14px}
    #libdlg .lib-tabs button{min-height:44px;background:transparent;color:var(--muted);padding:4px 2px;border:0;border-bottom:3px solid transparent;border-radius:0;font-weight:500;white-space:nowrap}
    #libdlg .lib-tabs button[aria-selected=true]{border-color:var(--accent);color:var(--accent);font-weight:650}
    #libdlg .lib-tabs button:focus-visible{outline-offset:-3px}
    #libdlg section.lib-more{border:none}
    #libdlg [role=tabpanel],#libdlg .lib-now{overflow:auto}
    #libdlg #lib-avail-list td{padding:7px 4px;font-size:calc(14px*var(--tz,1))}
    #libdlg #lib-avail-list td.num{white-space:nowrap}
    #libdlg #lib-avail-list td:last-child{text-align:right}
    #libdlg #lib-avail-list button{min-height:36px;color:var(--accent)}
    #libdlg .lib-ff{display:flex;flex-wrap:wrap;gap:6px 12px;align-items:center;margin:8px 0;padding:8px 0;border-bottom:1px solid var(--line)}#libdlg .lib-ff .go{margin-inline-start:auto;min-height:36px}
    @media(pointer:coarse){#libdlg .lib-ff .go{min-height:44px}}
    #libdlg .lib-i{display:none;width:44px;min-height:44px;margin:-6px 0;padding:0;border:0;background:none;color:var(--muted);vertical-align:middle;cursor:pointer}
    #libdlg .lib-i:focus-visible{outline:2px solid var(--accent);outline-offset:-6px}
    @media(pointer:coarse),(hover:none){#libdlg .lib-i{display:inline-flex;align-items:center;justify-content:center}}
    #libdlg .lib-tip{position:fixed;z-index:3;box-sizing:border-box;width:max-content;max-width:min(360px,calc(100vw - 8px));padding:7px 10px;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;box-shadow:0 3px 10px rgba(40,30,10,.18);font-size:calc(12.5px*var(--tz,1));line-height:1.4;font-weight:400;white-space:normal;text-align:left}
    #libdlg .lib-tip span{display:block}#libdlg .lib-tip span+span{margin-top:3px;color:var(--muted)}
    #libdlg .lib-folder{margin-top:14px;color:var(--muted);font-size:calc(13px*var(--tz,1))}
    @media(pointer:coarse){#libdlg #lib-avail-list button{min-height:44px}}
    #libdlg :is(#lib-cont,#lib-reg){min-width:0;margin:0;padding:0;border:0;overflow:auto}
    #libdlg :is(#lib-cont,#lib-reg) :is(td,th){white-space:nowrap}      /* names, dates and statuses stay on one line; a narrow screen scrolls the panel sideways */
#libdlg .lib-list-controls{display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin:10px 0}
#libdlg .lib-list-controls :is(select,button){min-height:36px;max-width:100%}
#libdlg #lib-cont .lib-list-controls button,#libdlg #lib-reg .lib-list-controls .sm{margin-inline-start:auto}
#libdlg :is(#lib-cont,#lib-reg) td{padding:10px 6px;font-size:calc(14px*var(--tz,1))}
#libdlg :is(#lib-cont,#lib-reg) td:first-child{width:1%}
#libdlg :is(#lib-cont,#lib-reg) tr>:last-child{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
#libdlg :is(#lib-cont,#lib-reg) summary{cursor:pointer;min-height:30px;padding:5px 0;font-weight:550}
#libdlg :is(#lib-cont,#lib-reg) details .sm{overflow-wrap:anywhere;white-space:pre-line}
#libdlg #lib-reg .sbadge{white-space:normal;display:inline-block}
#libdlg #lib-reg input[data-reg]{width:24px;height:24px;accent-color:var(--accent);cursor:pointer}
@media not (forced-colors:active){
#libdlg #lib-cont input[type=checkbox][role=switch]{box-sizing:border-box;appearance:none;-webkit-appearance:none;flex:none;position:relative;width:44px;height:26px;margin:0;border-radius:13px;border:2px solid var(--muted);background:var(--bg);cursor:pointer}
#libdlg #lib-cont input[role=switch]::before{content:"";position:absolute;top:3px;left:3px;width:16px;height:16px;border-radius:50%;background:var(--muted);box-sizing:border-box}
#libdlg #lib-cont input[role=switch]:checked{background:var(--accent);border-color:var(--accent)}
#libdlg #lib-cont input[role=switch]:checked::before{transform:translateX(18px);background:var(--on-accent)}
#libdlg #lib-cont input[role=switch]:focus-visible{outline:3px solid var(--accent);outline-offset:2px}
}
</style>`;
  const ensureCss = () => { if (!document.getElementById("libcss")) { const s = document.createElement("div"); s.id = "libcss"; s.innerHTML = dlgCss; document.head.appendChild(/** @type {Node} */ (s.firstChild)); } };
  // ------------------------------------------------------------ the folder of the libraries (libreria-cartella.js in the worker)
  // desktop: the native folder (the app keeps the path); Chrome / Edge: a folder chosen once (the handle lives in IndexedDB, the permission is asked at the first click of the visit);
  // anywhere else, and by default: the private file system of the browser (OPFS, `librerie/`), where the files are imported once.
  const BASE = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const T = () => (window.__TAURI__ && window.__TAURI__.core) || null;
  const LS = { get: (/** @type {string} */ k) => { try { return localStorage.getItem(k); } catch (e) { return null; } }, set: (/** @type {string} */ k, /** @type {string | null} */ v) => { try { if (v == null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch (e) { /* no storage */ } } };
  const dirDb = () => new Promise((ok, no) => { const r = indexedDB.open("mzlab-libdir", 1); r.onupgradeneeded = () => r.result.createObjectStore("h"); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  const dirGet = async () => { try { const db = await dirDb(); return await new Promise(ok => { const r = db.transaction("h").objectStore("h").get("dir"); r.onsuccess = () => { db.close(); ok(r.result || null); }; r.onerror = () => { db.close(); ok(null); }; }); } catch (e) { return null; } };
  const dirPut = async (/** @type {Bag | null} */ h) => { try { const db = await dirDb(); await new Promise(/** @type {(v?: any) => void} */ ok => { const t = db.transaction("h", "readwrite"); if (h) t.objectStore("h").put(h, "dir"); else t.objectStore("h").delete("dir"); t.oncomplete = () => { db.close(); ok(); }; t.onerror = () => { db.close(); ok(); }; }); } catch (e) { /* no storage */ } };
  // what the worker is told; `waiting` = a remembered folder that needs a click to be allowed again
  let /** @type {Bag} */ folderMsg = { mode: "opfs" }, /** @type {Promise<void> | null} */ folderInit = null, /** @type {Bag | null} */ waiting = null;
  const folderInfo = { mode: "opfs", name: "", needsGrant: false };
  // the folder of the computer needs showDirectoryPicker (capacita.js)
  const folderOk = () => !!(window.CAPACITA ? CAPACITA.ha("cartellaLocale") : true) && !!/** @type {any} */ (window).showDirectoryPicker;
  function folderStart() {
    if (!folderInit) folderInit = (async () => {
      if (window.MZLAB_DESKTOP) { folderMsg = { mode: "native", base: BASE }; folderInfo.mode = "native"; return; }
      if (folderOk() && LS.get(NOMI.KEY("lib.folder")) === "fs") {
        const h = await dirGet();
        if (h) {
          let perm = "prompt"; try { perm = await h.queryPermission({ mode: "readwrite" }); } catch (e) { /* old handle */ }
          folderInfo.name = h.name;
          if (perm === "granted") { folderMsg = { mode: "fs", handle: h }; folderInfo.mode = "fs"; }
          else { waiting = h; folderInfo.needsGrant = true; document.addEventListener("pointerdown", grantOnce, { capture: true, once: true }); document.addEventListener("keydown", grantOnce, { capture: true, once: true }); }
        }
      }
    })();
    return folderInit;
  }
  async function grantOnce() {
    const h = waiting; if (!h) return;
    try { if ((await h.requestPermission({ mode: "readwrite" })) === "granted") { waiting = null; folderInfo.needsGrant = false; folderInfo.mode = "fs"; folderMsg = { mode: "fs", handle: h }; await pushFolder(); changed(); } } catch (e) { /* refused: the browser folder stays */ }
  }
  const pushFolder = () => call1("folder", folderMsg);
  /** @type {(() => void)[]} */ const listeners = []; const changed = () => listeners.forEach(f => { try { f(); } catch (e) { /* a window that is gone */ } });
  async function chooseFolder() {
    if (T()) { const r = await T().invoke("lib_choose_dir"); if (r) { folderMsg = { mode: "native", base: BASE }; await pushFolder(); } return; }
    const h = await /** @type {any} */ (window).showDirectoryPicker({ id: "mzlab-libs", startIn: "desktop", mode: "readwrite" });
    await dirPut(h); LS.set(NOMI.KEY("lib.folder"), "fs"); waiting = null; folderInfo.needsGrant = false; folderInfo.mode = "fs"; folderInfo.name = h.name; folderMsg = { mode: "fs", handle: h }; await pushFolder();
  }
  async function useBrowserFolder() { await dirPut(null); LS.set(NOMI.KEY("lib.folder"), null); waiting = null; folderInfo.needsGrant = false; folderInfo.mode = "opfs"; folderInfo.name = ""; folderMsg = { mode: "opfs" }; await pushFolder(); }
  // ------------------------------------------------------------ the «Librerie» window
  const STATES = /** @type {Record<string, string>} */ ({ pronta: "ok", da_indicizzare: "warn", aggiornamento: "warn", danneggiata: "bad" });
  const stLabel = (/** @type {string} */ st) => ({ pronta: I18N.t("lib.st.pronta"), da_indicizzare: I18N.t("lib.st.da_indicizzare"), aggiornamento: I18N.t("lib.st.aggiornamento"), danneggiata: I18N.t("lib.st.danneggiata") })[st] || st;
  const sections = () => [["spectra", I18N.t("lib.tab.spectra"), I18N.t("lib.avail.intro")], ["cont", I18N.t("lib.tab.cont"), I18N.t("lib.cont.sub")], ["reg", I18N.t("lib.tab.reg"), I18N.t("lib.reg.sub")]];
  const tabs = () => sections().map(([id, label, tip], i) => `<button role="tab" title="${EHt(tip)}" id="lib-tab-${id}" aria-controls="lib-${id}-more" aria-selected="${i === 0}" tabindex="${i ? -1 : 0}">${label}</button>`).join("");
  // the Contaminants tab holds the list itself (liste.js), drawn when it is shown and emptied with the window: the side panel has the same controls
  const contTab = (/** @type {any} */ d) => { const box = d.querySelector("#lib-cont"); if (d.querySelector("#lib-cont-more").hidden) return; import("./libreria-contaminanti.js").then(m => m.mount(box)).catch(e => { box.textContent = I18N.why(e); }); };
  function bindTabs(/** @type {HTMLElement} */ box) {
    const buttons = Array.from(box.querySelectorAll("button")).filter(b => b.getAttribute("role") === "tab");
    const panels = Array.from(box.querySelectorAll("[role=tabpanel]"));
    function select(/** @type {number} */ active) {
      panels.forEach((p, i) => {
        const on = active === i;
        buttons[i].setAttribute("aria-selected", String(on));
        buttons[i].tabIndex = on ? 0 : -1;
        p.toggleAttribute("hidden", !on);
      });
      contTab(box);
    }
    buttons.forEach((b, i) => {
      b.addEventListener("click", () => select(i));
      b.addEventListener("keydown", (/** @type {KeyboardEvent} */ event) => {
        if (!(event instanceof KeyboardEvent)) return;
        const n = buttons.length;
        const to = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 };
        if (!Object.hasOwn(to, event.key)) return;
        event.preventDefault();
        const next = to[/** @type {keyof typeof to} */ (event.key)];
        select(next);
        if (buttons[next] instanceof HTMLElement) buttons[next].focus();
      });
    });
  }
  const dlgHtml = () => `<div class="top" style="display:flex;align-items:center"><h3 id="libdlg-title" style="margin:0;flex:1" title="${I18N.t("lib.intro")}">${I18N.t("lib.title")}</h3><button class="x" id="lib-x" title="${I18N.t("common.close")}" aria-label="${I18N.t("common.close")}">&times;</button></div>
    <div class="lib-tabs" role="tablist" aria-label="${I18N.t("lib.title")}">${tabs()}</div>
    <section id="lib-spectra-more" role="tabpanel" aria-labelledby="lib-tab-spectra"><div id="lib-list" class="lib-now"></div><div class="lib-row"><button id="lib-fall" hidden>${I18N.t("lib.indexAll")}</button></div>
    <div class="lib-add drop" id="lib-drop" title="${I18N.t("lib.drop")} ${I18N.t("lib.add.nist")}"><button id="lib-pick" class="go">${I18N.t("lib.pick")}</button> <button id="lib-pickdir">${I18N.t("lib.pickDir")}</button> <button id="lib-edit" title="${I18N.t("lib.edit.open.tip")}">${I18N.t("lib.edit.open")}</button>
      <input type="file" id="lib-file" accept=".msp,.msl,.mgf,.json,.jsonl,.ndjson,.txt,.mzlib" multiple hidden><input type="file" id="lib-dirin" webkitdirectory multiple hidden></div>
    <div id="lib-st"></div>
    <details class="lib-more" id="lib-find"><summary>${I18N.t("lib.find.title")}</summary><div id="lib-find-box"></div></details>
    <div id="lib-ff"></div><div id="lib-coverage"></div><div id="lib-zip" class="lib-row"></div><div id="lib-avail-list" aria-live="polite" aria-label="${I18N.t("lib.avail")}" ></div><p id="lib-about" class="sm">${I18N.t("lib.about")} <a href="https://mzcommons.github.io/mzlab/docs/hr/library-build.html" target="_blank" rel="noopener noreferrer">${I18N.t("lib.about.link")}</a></p>
    </section><section class="lib-more" id="lib-cont-more" hidden role="tabpanel" aria-labelledby="lib-tab-cont"><fieldset class="lib-reg" id="lib-cont" aria-label="${I18N.t("lib.cont.title")}"></fieldset></section>
    <section class="lib-more" id="lib-reg-more" hidden role="tabpanel" aria-labelledby="lib-tab-reg"><fieldset class="lib-reg" id="lib-reg" aria-label="${I18N.t("normative.lib.title")}"></fieldset></section>
    <p class="sm muted" id="lib-fpersist" role="note" hidden>${I18N.t("lib.folder.persistNo")}</p>
    <details class="lib-more lib-folder" id="lib-fmore"><summary id="lib-fsum">${I18N.t("lib.folder")}: <span id="lib-fwhere"></span> <span class="sm muted" id="lib-space"></span></summary>
      <div class="sm lib-row"><button id="lib-fchoose" hidden></button> <button id="lib-fgrant" hidden>${I18N.t("lib.folder.grant")}</button> <button id="lib-fbrowser" hidden>${I18N.t("lib.folder.browser")}</button> <button id="lib-fscan">${I18N.t("lib.folder.scan")}</button></div>
      </details>
    <div id="lib-avail-run"><div id="lib-avail-st" class="sm" aria-live="polite"></div><button id="lib-avail-cancel" hidden>${I18N.t("lib.avail.cancel")}</button></div>`;
  async function open() {
    ensureCss(); await folderStart();
    let d = /** @type {any} */ (document.getElementById("libdlg"));
    if (!d) {
      d = document.createElement("dialog"); d.id = "libdlg"; d.setAttribute("aria-labelledby", "libdlg-title"); document.body.appendChild(d);
      d.innerHTML = dlgHtml();
      bindTabs(d);
      d.querySelector("#lib-x").onclick = () => d.close();
      d.addEventListener("close", () => { d.querySelector("#lib-cont").textContent = ""; if (!busy) { queuedDone = false; /** @type {Bag} */ (window).LIB.pending = null; } });      // closed without a download: the waiting search is dropped
      const input = d.querySelector("#lib-file"), dirin = d.querySelector("#lib-dirin"), drop = d.querySelector("#lib-drop");
      d.querySelector("#lib-pick").onclick = () => input.click();
      d.querySelector("#lib-pickdir").onclick = () => dirin.click();
      d.querySelector("#lib-edit").onclick = () => import("./libreria-editor.js").then(m => m.openEditor({ call, saveBlob, lab: /** @type {any} */ (window).LIB.myLab, changed: refresh })).catch(e => { d.querySelector("#lib-st").textContent = I18N.why(e); });
      d.querySelector("#lib-fchoose").onclick = async (/** @type {Event} */ ev) => { if (!T() && !folderOk()) { CAPACITA.serve("cartella", /** @type {HTMLElement} */ (ev.currentTarget)); return; } try { await chooseFolder(); } catch (e_) { const e = /** @type {Lanciato} */ (e_); if (e && e.name !== "AbortError") d.querySelector("#lib-st").innerHTML = `<div class="err">${EHt(e.message)}</div>`; } refresh(); };
      d.querySelector("#lib-fgrant").onclick = async () => { await grantOnce(); refresh(); };
      d.querySelector("#lib-fbrowser").onclick = async () => { await useBrowserFolder(); refresh(); };
      d.querySelector("#lib-fscan").onclick = () => refresh();
      d.querySelector("#lib-fall").onclick = () => indexAll();
      d.querySelector("#lib-avail-cancel").onclick = () => { if (T()) T().invoke("lib_cancel"); else call("cancel"); };
      input.onchange = () => { addFiles([...input.files]); input.value = ""; };
      dirin.onchange = () => { addFiles([...dirin.files].filter(f => /\.(msp|msl|mgf|json|jsonl|ndjson|mzlib)$/i.test(f.name))); dirin.value = ""; };
      drop.ondragover = (/** @type {DragEvent} */ e) => { e.preventDefault(); drop.classList.add("over"); }; drop.ondragleave = () => drop.classList.remove("over");
      drop.ondrop = (/** @type {DragEvent} */ e) => { e.preventDefault(); drop.classList.remove("over"); addFiles([.../** @type {DataTransfer} */ (e.dataTransfer).files]); };
      listeners.push(() => { if (d.open) refresh(); });
      // the regulatory lists: a module of its own, loaded with the window
      d.querySelector("#lib-find").addEventListener("toggle", (/** @type {Event} */ ev) => { if (/** @type {HTMLDetailsElement} */ (ev.target).open) import("./libreria-trova.js").then(m => m.mount(d.querySelector("#lib-find-box"), call)).catch(() => {}); }, { once: true });
      import("./libreria-normative.js").then(m => m.mount(d.querySelector("#lib-reg"))).catch(e => { d.querySelector("#lib-reg").textContent = I18N.why(e); });
    }
    if (!d.open) d.showModal();
    contTab(d);      // on every open: the switches may have changed in the side panel
    delete d.dataset.auto; refresh(); if (/** @type {any} */ (globalThis).MZLAB_DESKTOP || /** @type {any} */ (globalThis).MZLAB_AUTO_CATALOGS === true || !/^(127\.0\.0\.1|localhost|\[::1\])$/.test(location.hostname)) loadCatalog().then(autoUpdate); else showLinksOnly();      // the list of ready libraries comes by itself (the site's own catalogue)
  }
  let /** @type {string[]} */ toIndex = [], libraryCount = 0;
  async function refresh() {
    const d = /** @type {any} */ (document.getElementById("libdlg")); if (!d) return;
    const box = d.querySelector("#lib-list");
    try {
      const ui = await loadTips(), r = await call("list"), L = r.libs, V = r.voci || [], inV = new Set(V.map((/** @type {Bag} */ v) => v.id));
      const f = r.folder || { mode: folderInfo.mode, name: "" };
      d.querySelector("#lib-fwhere").innerHTML = `<b>${EHt(f.mode === "native" ? I18N.t("lib.folder.native", { name: f.name }) : f.mode === "fs" ? I18N.t("lib.folder.fs", { name: folderInfo.name || f.name }) : I18N.t("lib.folder.opfs"))}</b>${r.folderError ? ` <span class="err">${EHt(I18N.t("lib.folder.error", { name: r.folderError }))}</span>` : ""}`;
      const bc = d.querySelector("#lib-fchoose"); bc.hidden = false; if (!T() && !folderOk()) CAPACITA.serve("cartella", bc); bc.textContent = I18N.t(T() ? "lib.folder.change" : "lib.folder.choose");
      d.querySelector("#lib-fgrant").hidden = !folderInfo.needsGrant; d.querySelector("#lib-fbrowser").hidden = !(folderOk() && !T() && (folderInfo.mode === "fs" || folderInfo.needsGrant));
      d.querySelector("#lib-fsum").title = f.mode === "opfs" ? I18N.t("lib.folder.noteOpfs") : ""; d.querySelector("#lib-fpersist").hidden = true;
      if (folderInfo.needsGrant || r.folderError) d.querySelector("#lib-fmore").open = true;     // a folder that needs a click must not hide behind the fold
      toIndex = V.filter((/** @type {Bag} */ v) => v.tipo === "sorgente" && (v.stato === "da_indicizzare" || v.stato === "danneggiata")).map((/** @type {Bag} */ v) => v.nome);
      d.querySelector("#lib-fall").hidden = toIndex.length < 2;
      const row = (/** @type {string} */ name, /** @type {string} */ file, /** @type {number | null | undefined} */ n, /** @type {number | undefined} */ size, /** @type {string} */ pol, /** @type {string} */ st, /** @type {string | undefined} */ extra, /** @type {string | undefined} */ rm, /** @type {string | undefined} */ idx, /** @type {string | undefined} */ title, /** @type {number | null | undefined} */ drop, holds = "") => `<tr${holds ? " data-tiprow" : ""}><td title="${EHt(file)}">${EHt(name)}${holds ? tipHtml("lib-tip-in-" + file.replace(/\W/g, "_"), name, [holds, I18N.t("lib.energy.tip")]) : ""}</td><td class="num">${n == null ? "" : fmtN(n)}</td><td class="num">${size ? fmtN(Math.round(size / 1e5) / 10) + " MB" : ""}</td><td>${pol}</td><td class="num" ${title ? `title="${EHt(title)}"` : ""}>${drop == null ? "" : fmtN(drop)}</td><td><span class="sbadge st-${STATES[st] || "ok"}">${EHt(stLabel(st))}</span>${extra || ""}</td><td>${idx}${rm}</td></tr>`;
      // a package read from its header states no polarity counts: nothing is shown rather than zeros
      const polOf = (/** @type {Bag | null | undefined} */ i) => (i && (i.pos || i.neg) ? `ESI+ ${fmtN(i.pos || 0)}, ESI&minus; ${fmtN(i.neg || 0)}${i.n - (i.pos || 0) - (i.neg || 0) > 0 && (i.pos || i.neg) ? ", ? " + fmtN(i.n - i.pos - i.neg) : ""}` : "");
      const titles = new Map(L.filter((/** @type {Bag} */ l) => l.catalogName).map((/** @type {Bag} */ l) => [l.id, l.catalogName]));
      const held = new Map(L.map((/** @type {Bag} */ l) => [l.id, l.holds]));      // what the catalog says of an installed package; not for one that has an update, where it speaks of the new version
      const rows = V.map((/** @type {Bag} */ v) => row(titles.get(v.id) || CARTELLA_stem(v.nome), v.nome, v.info && v.info.n, v.size, held.get(v.id)?.ei ? "EI" : polOf(v.info), v.stato,
        v.nuova ? ` <span class="sm">${EHt(I18N.t("lib.st.newer", { v: v.nuova }))}</span>` : cautionBadge(held.get(v.id)), v.stato === "pronta" || v.stato === "aggiornamento" || v.tipo !== "sorgente" ? `<button data-rm="${EHt(v.id)}">${I18N.t("lib.remove")}</button>` : "",
        v.tipo === "sorgente" && (v.stato === "da_indicizzare" || v.stato === "danneggiata") ? `<button data-idx="${EHt(v.nome)}">${I18N.t("lib.index")}</button> ` : "", v.stato === "danneggiata" ? I18N.t("lib.st.damagedHint") : "", v.info && v.info.dropped, v.stato === "pronta" && v.versione ? contentText(held.get(v.id)) : ""));
      const legacy = L.filter((/** @type {Bag} */ l) => !inV.has(l.id) && !l.cartella).map((/** @type {Bag} */ l) => row(l.name, l.file, l.n, l.size, polOf(l), l.legacyError ? "danneggiata" : "pronta", l.legacyError ? ` <span class="sm err">${EHt(I18N.t("lib.st.notConverted", { detail: l.legacyError.detail }))}</span>` : "", `<button data-rm="${EHt(l.id)}">${I18N.t("lib.remove")}</button>`, "", I18N.t("lib.droppedTitle", { prec: l.noPrec, peaks: l.noPeaks, broken: l.broken }), l.dropped));
      const nSp = V.reduce((/** @type {number} */ a, /** @type {Bag} */ v) => a + ((v.info && v.info.n) || 0), 0) + legacy.reduce((/** @type {number} */ a, /** @type {Bag} */ l) => a + (l.n || 0), 0);
      libraryCount = V.length + legacy.length;
      const nMb = fmtN(Math.round((V.reduce((/** @type {number} */ a, /** @type {Bag} */ v) => a + (v.size || 0), 0) + L.filter((/** @type {Bag} */ l) => !inV.has(l.id) && !l.cartella).reduce((/** @type {number} */ a, /** @type {Bag} */ l) => a + (l.size || 0), 0)) / 1e5) / 10);      // the Size column added up
      box.innerHTML = rows.length + legacy.length ? `<p class="lib-sum" title="${EHt(I18N.t("lib.sum.tip", { spectra: fmtN(nSp), mb: nMb }))}">${I18N.t("lib.sum", { n: rows.length + legacy.length })}</p><table><tr><th>${I18N.t("lib.col.library")}</th><th class="num">${I18N.t("lib.col.spectra")}</th><th class="num">${I18N.t("lib.col.size")}</th><th>${I18N.t("lib.col.polarity")}</th><th class="num">${I18N.t("lib.col.dropped")}</th><th>${I18N.t("lib.col.state")}</th><th></th></tr>${rows.join("")}${legacy.join("")}</table>` : `<p class="muted sm">${I18N.t("lib.none")}</p>`;
      const remove = async (/** @type {HTMLButtonElement} */ b) => { b.disabled = true; await call("remove", { id: b.dataset.rm }); await refresh(); return libraryCount; };
      box.querySelectorAll("[data-rm]").forEach((/** @type {HTMLButtonElement} */ b) => b.onclick = () => ui ? ui.removeRow(d, b, remove) : remove(b));
      box.querySelectorAll("[data-idx]").forEach((/** @type {HTMLButtonElement} */ b) => b.onclick = () => indexOne(/** @type {string} */ (b.dataset.idx)));
      if (avail && !busy) { try { avail = { ...(await call("catalog", { cached: true })), cfg: avail.cfg }; renderAvail(); } catch (_) { /* the list stays as it was */ } }     // a removed package becomes selectable again
      if (navigator.storage && navigator.storage.estimate) { const s = await navigator.storage.estimate(); d.querySelector("#lib-space").textContent = f.mode === "opfs" || f.mode == null ? I18N.t("lib.space", { mb: Math.round((s.usage || 0) / 1e6) }) + (r.opfs ? "" : " " + I18N.t("lib.noOpfs")) : ""; }
      if (f.mode === "opfs" && navigator.storage && /** @type {any} */ (navigator.storage).persist) import("./archivio.js").then(m => m.persistOnce()).then(() => navigator.storage.persisted()).then(p => { d.querySelector("#lib-fsum").title = I18N.t("lib.folder.noteOpfs"); d.querySelector("#lib-fpersist").hidden = p; }).catch(() => {});      // refused: one calm line, always in view. Not awaited: Firefox asks the person, the list must not wait for the answer
    } catch (e_) { const e = /** @type {Lanciato} */ (e_); box.innerHTML = h`<p class="err">${e.message}</p>`; }
  }
  const CARTELLA_stem = (/** @type {string} */ n) => String(n).replace(/\.(msp|msl|mgf|json|jsonl|ndjson|txt|mzlib)$/i, "");
  // the result of an import: spectra, those discarded, cut peaks (lib.cutN) and parser anomalies (comma, count, charge, half-peak, broken)
  const doneNotes = (/** @type {Bag} */ i) => [i.commaMixed ? I18N.t("lib.commaMixed") : i.commaAmbig ? I18N.t("lib.commaAmbigN", { n: fmtN(i.commaAmbig), first: i.commaFirst || "?" }) : "", i.chargeConflict ? I18N.t("lib.chargeConflictN", { n: fmtN(i.chargeConflict) }) : "", i.countMismatch ? I18N.t("lib.countMismatchN", { n: fmtN(i.countMismatch) }) : "", i.halfPeak ? I18N.t("lib.halfPeakN", { n: fmtN(i.halfPeak) }) : "", i.broken ? I18N.t("lib.brokenN", { n: fmtN(i.broken) }) : ""].filter(Boolean).join(" ");
  const doneLine = (/** @type {string} */ name, /** @type {Bag} */ i) => { const note = doneNotes(i); return `<div class="sm">${EHt(name)}: ${I18N.t("lib.doneN", { n: fmtN(i.n) })}${i.dropped ? ", " + I18N.t("lib.droppedN", { n: fmtN(i.dropped) }) : ""}.${i.cut ? " " + I18N.t("lib.cutN", { n: fmtN(i.cut), max: fmtN(i.cutAt) }) : ""}${note ? " " + EHt(note) : ""}</div>`; };
  async function indexOne(/** @type {string} */ name) {
    const st = document.querySelector("#libdlg #lib-st");
    st.innerHTML = h`<div class="sm"><label for="lib-reading">${name}: ${raw(I18N.t("lib.reading"))}</label></div><progress id="lib-reading" max="1" value="0"></progress>`;
    try {
      const r = await call("index", { name }, (/** @type {Bag} */ m) => { st.innerHTML = `<div class="sm"><label for="lib-reading">${EHt(name)}: ${I18N.t("lib.readN", { n: fmtN(m.n), pct: Math.round(m.read / m.total * 100) })}</label></div><progress id="lib-reading" max="${m.total}" value="${m.read}"></progress>`; });
      st.innerHTML = doneLine(name, r.info);
    } catch (e_) { const e = /** @type {Lanciato} */ (e_); st.innerHTML = h`<div class="err">${name}: ${e.message}</div>`; }
    await refresh();
  }
  async function indexAll() { for (const n of [...toIndex]) await indexOne(n); }
  // ------------------------------------------------------------ the public packages («Disponibili»): the list comes from the site (or, in the app, from the native side) only when the user asks
  /** @type {Bag[]} */ let webLinks = [];
  let /** @type {any} */ avail = null, busy = false, queuedDone = false;
  const active = new Set(), pending = new Set();   // ids being downloaded now / waiting for their turn   // the catalog from the worker: null until first loaded
  const mb = (/** @type {number} */ n) => fmtN(Math.round(n / 1e5) / 10);
  const avLabel = (/** @type {string} */ st) => ({ new: I18N.t("lib.avail.st.new"), update: I18N.t("lib.avail.st.update"), installed: I18N.t("lib.avail.st.installed"), local: I18N.t("lib.avail.st.local"), damaged: I18N.t("lib.avail.st.damaged") })[st] || st;
  // answered by the native side (listed so that tools/controlla_i18n.py sees the keys)
  const NATIVE_ERRORS = ["lib.dl.err.host", "lib.dl.err.externalOff"];
  function errText(/** @type {string} */ key, /** @type {Bag | undefined} */ params) {
    // The worker supplies named parameters. Native downloads and ZIP installs give one detail instead.
    const { detail, id, what = detail, status = /^[1-5]\d{2}$/.test(detail) ? detail : null } = params || {};
    // A redirect failure has no HTTP status. A version comparison is not a package id.
    if ((key === "lib.dl.err.http" && !status) || (key === "lib.dl.err.version" && !id) || (key === "lib.dl.err.hash" && !what))
      return detail ? I18N.t("error.generic", { detail }) : I18N.t("lib.err.io");
    return I18N.t(NATIVE_ERRORS.includes(key) || key.startsWith("lib.dl.err.") ? key : "lib.dl.err.io", { ...params, what, status });
  }
  // the native side answers a JSON text: the result, or {status:"error", error_key, detail}
  /** @param {string} cmd @param {Bag} [args] */ async function nativeJson(cmd, args) {
    const j = JSON.parse(await T().invoke(cmd, args));
    if (j.status === "error") throw new Error(errText(j.error_key, { detail: j.detail }));
    return j;
  }
  async function loadCatalog() {
    const d = /** @type {any} */ (document.getElementById("libdlg")), box = d.querySelector("#lib-avail-list");
    box.innerHTML = `<p class="sm muted">${I18N.t("lib.reading")}</p>`;
    try {
      const cat = T() ? await call("catalog", { cat: (await nativeJson("lib_catalog")).catalog }) : await call("catalog");
      const news = JSON.stringify(cat.cat) !== JSON.stringify(avail?.cat);
      avail = { ...cat, cfg: T() ? await T().invoke("lib_get_config") : null };      // set in one step: a refresh in between must not copy a missing cfg
      renderAvail(); if (news) refresh();      // the rows of the installed packages say what the catalogue says, and the list may have come before it
    } catch (e_) {
      const e = /** @type {Lanciato} */ (e_); 
      await loadLinks([]); const links = webLinks.map(linkRow);
      box.innerHTML = h`<p class="err">${e.message}</p>` + (links.length ? `<table>${links.join("")}</table>` : "");      // the links need no catalogue
    }
  }
  // a row of the list: only the name; its description is in the tooltip (libreria-tip.js), never under the name
  let /** @type {(id: string, name: string, lines: (string | null | undefined)[]) => string} */ tipHtml = () => "", /** @type {(p: any) => string} */ contentText = () => "", /** @type {(p: any) => string} */ cautionBadge = () => "";
  async function loadTips() { try { const m = await import("./libreria-tip.js"); tipHtml = m.tipHtml; contentText = m.contentText; cautionBadge = m.cautionBadge; m.bindTips(/** @type {HTMLElement} */ (document.getElementById("libdlg"))); return m; } catch (_) { /* the list works without them */ } }
  const linkRow = (/** @type {Bag} */ l) => `<tr data-tiprow><td><a href="${EHt(l.url)}" target="_blank" rel="noopener noreferrer" aria-describedby="lib-tip-${l.id}">${EHt(l.name)} ${l.out}</a>${tipHtml("lib-tip-" + l.id, l.name, [l.why, l.get, l.license])}</td><td></td><td></td><td></td></tr>`;
  async function loadLinks(/** @type {string[]} */ ids) { await loadTips(); try { webLinks = await (await import("./libreria-link.js")).rows(ids); } catch (_) { webLinks = []; } }
  // no automatic catalogue (development server): the web links still show, they need no catalogue
  async function showLinksOnly() {
    const box = /** @type {any} */ (document.getElementById("libdlg")).querySelector("#lib-avail-list");
    await loadLinks([]); const rows = webLinks.map(linkRow); box.innerHTML = rows.length ? `<table>${rows.join("")}</table>` : "";
  }
  // the weekly update of the libraries already installed (always on, no switch): the plan only names the changed ones (once a week), the download is the one of a click
  async function autoUpdate() {
    if (busy || !avail) return;
    let r; try { r = T() ? await nativeJson("lib_auto_plan") : await call("autoplan", { cached: true }); } catch (_) { return; }      // a failed check says nothing: the list above shows what can be updated
    /** @type {any} */ (document.getElementById("libdlg")).dataset.auto = r.skipped || (r.ids.length ? "update" : "current");      // what the check decided (the tests wait on it)
    const ids = (r.ids || []).filter((/** @type {string} */ id) => avail.cat.libraries.some((/** @type {Bag} */ p) => p.id === id));
    if (ids.length) downloadTicked(ids, true);
  }
  async function renderAvail() {
    await loadLinks(avail.cat.libraries.map((/** @type {Bag} */ p) => p.id));
    const d = /** @type {any} */ (document.getElementById("libdlg")), box = d.querySelector("#lib-avail-list"), A = avail, st = new Map(A.avail.map((/** @type {Bag} */ a) => [a.id, a.stato]));
    const transfer = (/** @type {Bag} */ p) => p.transport?.format === "mzlt/1" ? p.transport.size : p.size;
    const tip = (/** @type {Bag} */ p) => [I18N.t("lib.avail.tip", { n: fmtN(p.spectra), mb: mb(transfer(p)), v: p.version }), p.license, p.attribution, p.source_url].filter(Boolean).join("\n");
    // each library once: what is already loaded is in the list above, so only what can still be downloaded is here; the badge says why a row is not plain «new»
    const rows = A.cat.libraries.filter((/** @type {Bag} */ p) => (st.get(p.id) || "new") !== "installed").map((/** @type {Bag} */ p) => { const s = st.get(p.id) || "new";
      return `<tr data-tiprow><td>${EHt(p.name)}${tipHtml("lib-tip-" + p.id, p.name, [p.description, contentText(p)])}</td><td class="num" title="${EHt(tip(p))}">${mb(transfer(p))} MB</td><td>${s === "new" ? "" : `<span class="sbadge st-${s === "damaged" ? "bad" : "warn"}">${avLabel(s)}</span>`}${cautionBadge(p)}</td><td><button data-one="${EHt(p.id)}"${p.description ? ` aria-describedby="lib-tip-${EHt(p.id)}"` : ""} aria-label="${EHt(I18N.t("lib.one", { name: p.name }))}">${I18N.t("lib.avail.go")}</button></td></tr>`; });
    const links = webLinks.map(linkRow);
    const ext = A.cfg && A.cfg.external ? A.cat.external : [];
    // desktop app: the opt-in to external sources lives here, next to what it lists (it was a Settings switch); off until the user ticks it
    const xon = A.cfg && (A.cat.external || []).length ? `<label class="sm" style="display:block;margin-top:6px" title="${EHt(I18N.t("lib.avail.ext.on.title"))}"><input type="checkbox" id="lib-ext"${A.cfg.external ? " checked" : ""}> ${I18N.t("lib.avail.ext.on")}</label>` : "";
    const xrows = ext.map((/** @type {Bag} */ e) => `<tr data-tiprow><td>${EHt(e.name)}${tipHtml("lib-tip-x-" + e.id, e.name, [e.note || e.description])}</td><td class="num">${e.size ? mb(e.size) + " MB" : ""}</td><td title="${EHt(e.license || "")}">${EHt((e.license || "").split(":")[0])}</td><td><button data-one="${EHt(e.id)}"${e.note || e.description ? ` aria-describedby="lib-tip-x-${EHt(e.id)}"` : ""} aria-label="${EHt(I18N.t("lib.one", { name: e.name }))}">${I18N.t("lib.avail.go")}</button></td></tr>`);
    const html = (rows.length + links.length ? `<table>${rows.join("")}${links.join("")}</table>` : "")
      + xon + (xrows.length ? `<table title="${EHt(I18N.t("lib.avail.ext.hint"))}">${xrows.join("")}</table>` : "");
    // the list is drawn again two or three times while the window opens: with the same rows its buttons stay, or a press on «Download» loses its click
    if (box._html !== html || !box.firstElementChild || box.firstElementChild !== box._first) { box.innerHTML = html; box._html = html; box._first = box.firstElementChild; }
    box.querySelectorAll("button[data-one]").forEach((/** @type {HTMLButtonElement} */ b) => {
      const id = b.dataset.one; b.disabled = active.has(id) || pending.has(id);   // other rows stay usable: a click queues them
      const label = I18N.t(pending.has(id) ? "lib.avail.queued" : active.has(id) ? "lib.avail.active" : "lib.avail.go");
      if (b.textContent !== label) b.textContent = label;      // Safari drops the click when the text under the finger is replaced, even by the same words
      b.onclick = () => downloadTicked([id || ""]);
    });
    import("./libreria-pick.js").then(m => m.coverage(d.querySelector("#lib-coverage"), { avail: A, count: libraryCount, download: downloadTicked, mb, contentText, busy: () => busy })).catch(() => {});
    import("./libreria-pick.js").then(m => m.mount(d.querySelector("#lib-ff"), { avail: A, call, download: downloadTicked, mb, tipHtml, busy: () => busy })).catch(() => {});      // «For this file»: the packages that fit the open files
    import("./libreria-zip.js").then(m => m.mount(d.querySelector("#lib-zip"), { T, errText, refresh, reload: async () => { avail = { ...(await call("catalog", { cached: true })), cfg: avail.cfg }; renderAvail(); } })).catch(() => {});      // «Install from file…» (app only)
    const xb = d.querySelector("#lib-ext");
    if (xb) xb.onchange = async () => {
      try { await T().invoke("lib_set_external", { on: xb.checked }); A.cfg = await T().invoke("lib_get_config"); } catch (_) { xb.checked = !xb.checked; return; }
      renderAvail();
    };
  }
  async function downloadTicked(/** @type {string[]} */ sel, /** @type {boolean} */ auto = false) {
    const d = /** @type {any} */ (document.getElementById("libdlg")), st = d.querySelector("#lib-avail-st"), cn = d.querySelector("#lib-avail-cancel");
    const isExt = (/** @type {string} */ id) => !!avail.cat.external.find((/** @type {Bag} */ e) => e.id === id);
    const ids = sel.filter(id => !isExt(id)), xids = sel.filter(isExt);
    if (busy) {   // a run is going: the new rows wait their turn; only the running ones are locked
      const add = [...ids, ...xids].filter(id => !active.has(id) && !pending.has(id));
      add.forEach(id => pending.add(id));
      if (add.length) renderAvail();
      return;
    }
    if (!ids.length && !xids.length) return;
    [...ids, ...xids].forEach(id => active.add(id));
    const lockRows = (/** @type {boolean} */ lock) => { if (!lock) active.clear(); d.querySelectorAll("[data-one]").forEach((/** @type {HTMLButtonElement} */ b) => { const id = b.dataset.one; b.disabled = lock && active.has(id); }); };
    lockRows(true); busy = true; cn.hidden = false;
    renderAvail();
    const name = (/** @type {string} */ id) => (avail.cat.libraries.find((/** @type {Bag} */ p) => p.id === id) || avail.cat.external.find((/** @type {Bag} */ e) => e.id === id) || { name: id }).name;
    const all = [...ids, ...xids]; st.innerHTML = "";
    const A = (await import("./avanzamento.js")).avanza(st, { title: I18N.t(auto ? "lib.auto.job" : "lib.avail.job"), n: all.length, cancel: false });      // the shared progress panel; «Cancel» stays the button of the window
    let cur = "";
    // the bar counts each package by its size; a package that is prepared after its download (unpacked, indexed) keeps the last fifth of its share for that
    const part = all.map(id => { const p = avail.cat.libraries.find((/** @type {Bag} */ x) => x.id === id); return { size: Number(p ? (p.transport || p).size : 0) || 1e6, prep: p && p.index === "rebuild" ? 0.2 : 0 }; }), sum = part.reduce((a, p) => a + p.size, 0);
    const show = (/** @type {Bag} */ m) => {
      const k = Math.max(0, all.indexOf(m.id)), p = part[k], got = (m.bytes / m.total) * (1 - p.prep) + (m.frac || 0) * p.prep;
      if (m.id !== cur) { cur = m.id; A.item(k + 1, name(m.id)); }
      A.set(m.total ? (part.slice(0, k).reduce((a, x) => a + x.size, 0) + got * p.size) / sum : null,
        m.phase ? I18N.t(m.phase === "unpack" ? "lib.avail.unpack" : "lib.avail.index") : I18N.t(m.waiting ? "lib.avail.wait" : "lib.avail.progress", { mb: mb(m.bytes), total: mb(m.total) }));
    };
    let off = /** @type {any} */ (null); const fails = []; let done = 0;
    try { await (await prendi()).turn(async () => {      // after a download of the assistant that is going: the engine has one «cancel» for all
      const bus = window.__TAURI__ && window.__TAURI__.event;      // beside `core`, not inside it
      if (bus) off = await bus.listen("lib-progress", (/** @type {{ payload: Bag }} */ ev) => show(ev.payload));
      if (ids.length) {
        if (T()) { const r = await nativeJson("lib_download", { ids }); done += r.done.length; (r.failed || []).forEach((/** @type {Bag} */ f) => fails.push(`${name(f.id)}: ${errText(f.error_key, { detail: f.detail, id: f.id })}`)); }
        else { const r = await call("download", { ids }, show); done += r.done.length; r.failed.forEach((/** @type {Bag} */ f) => fails.push(`${name(f.id)}: ${errText(f.key, f.params)}`)); }
      }
      for (const id of xids) {
        try { await nativeJson("lib_download_external", { id }); done++; const e = avail.cat.external.find((/** @type {Bag} */ x) => x.id === id); await refresh(); await indexOne(`${e.id}.${e.format}`); }
        catch (e_) { const e = /** @type {Lanciato} */ (e_); fails.push(`${name(id)}: ${e.message}`); }
      }
    }); } catch (e_) { const e = /** @type {Lanciato} */ (e_); fails.push(e.message); }
    finally { if (off) off(); lockRows(false); busy = false; cn.hidden = true; }
    fails.forEach(f => A.fail("", f)); for (let i = 0; i < done; i++) A.ok();
    A.end(done ? { head: I18N.t("lib.avail.done", { n: done }) } : undefined);
    try { avail = { ...(await call("catalog", { cached: true })), cfg: avail.cfg }; renderAvail(); } catch (e) { /* the list stays as it was */ }
    if (pending.size) { const next = [...pending]; pending.clear(); const known = (/** @type {string} */ id) => avail.cat.libraries.some((/** @type {Bag} */ p) => p.id === id) || isExt(id); const run = next.filter(known); if (run.length) downloadTicked(run); }
    await refresh();
    // the search that found no library waits here: once something is installed and no queued download is running, it closes and runs again
    const L = /** @type {Bag} */ (window).LIB, again = L.pending; if (!again) queuedDone = false; else if (done) queuedDone = true;
    if (queuedDone && again && !busy && !pending.size) { queuedDone = false; L.pending = null; d.close(); again(); }
  }
  /** Imports library files. Returns successful and failed names. Errors outside the dialog go to notices. */
  async function addFiles(/** @type {File[]} */ files) {
    const progress = document.createElement("div"), results = document.createElement("div");
    results.setAttribute("role", "status"); results.setAttribute("aria-atomic", "false");
    const show = (/** @type {string} */ html, done = false) => {
      const st = document.querySelector("#libdlg[open] #lib-st"); if (!st) return false;
      if (progress.parentNode !== st) st.replaceChildren(progress, results);
      progress.innerHTML = html;
      if (done) results.append(...progress.childNodes);
      return true;
    };
    /** @type {string[]} */ const ok = [], bad = [];
    for (const f of files) {
      show(`<div class="sm"><label for="lib-reading">${EHt(f.name)}: ${I18N.t("lib.reading")}</label></div><progress id="lib-reading" max="1" value="0"></progress>`);
      try {
        const r = await call("add", { file: f }, (/** @type {Bag} */ m) => { show(`<div class="sm"><label for="lib-reading">${EHt(f.name)}: ${I18N.t("lib.readN", { n: fmtN(m.n), pct: Math.round(m.read / m.total * 100) })}</label></div><progress id="lib-reading" max="${m.total}" value="${m.read}"></progress>`); });
        show(doneLine(f.name, r.info), true);
        ok.push(f.name);
      } catch (e_) {
        const e = /** @type {Lanciato} */ (e_); bad.push(f.name);
        if (!show(`<div class="err">${EHt(f.name)}: ${EHt(e.message)}</div>`, true)) window.toast(`${f.name}: ${e.message}`);
      }
      await refresh();
    }
    return { ok, bad };
  }
  // ------------------------------------------------------------ the query: the MS2 spectrum shown in a panel
  // MS2 scans of the same precursor (10 ppm) and the same peak (RT gaps up to 0.2 min), as «Identify all» groups them; 1 where the file is not DDA
  async function scansOf(/** @type {Bag} */ p) {
    try {
      if (p.avg && p.avg.length > 1) return p.avg.length;
      if (p.sid == null || p.k == null) return 1;
      const d = await J(`api/dda?k=${p.k}` + (window.HR && HR.q ? HR.q() : "")), i0 = d.sid.indexOf(p.sid), ion = d.ion || d.prec; if (i0 < 0 || !ion[i0]) return 1;
      const t0 = ion[i0], rts = d.rt.filter((/** @type {unknown} */ _, /** @type {number} */ i) => ion[i] && Math.abs(ion[i] - t0) <= t0 * 10e-6).sort((/** @type {number} */ a, /** @type {number} */ b) => a - b), j = rts.indexOf(d.rt[i0]); let n = 1;
      for (let a = j; a > 0 && rts[a] - rts[a - 1] <= 0.2; a--) n++;
      for (let a = j; a < rts.length - 1 && rts[a + 1] - rts[a] <= 0.2; a++) n++;
      return n;
    } catch (e) { return 1; }
  }
  async function searchFrom(/** @type {Pannello} */ p) {
    ensureCss();
    const q = queryOf(p);
    if (!q || !q.peaks.length) return info(I18N.t("lib.pickMs2"));
    // high resolution: «What is it?» (identity and analogs together, level and evidence)
    if (profOf(q.f).hr) return whatIs(p);
    // no library loaded: «Libraries» opens straight away instead of an empty window
    let nLib = 1; try { nLib = ((await call("list")).libs || []).length; } catch (_) { nLib = 1; }
    if (!nLib) { say("lib.loadFirstToast"); /** @type {Bag} */ (window).LIB.pending = () => searchFrom(p); return open(); }
    let d = /** @type {any} */ (document.getElementById("libres"));
    if (!d) { d = document.createElement("dialog"); d.id = "libres"; document.body.appendChild(d); }
    const w = q.isolation?.source === "window_center" ? q.isolation : null, prof = w ? { v: (w.hi - w.lo) / 2, unit: "Da" } : profOf(q.f), st = /** @type {any} */ ({ prec: q.prec != null ? +q.prec.toFixed(4) : null, v: prof.v, unit: prof.unit, frag: 0.5, res: null, sel: 0 });
    d.innerHTML = `<div class="top" style="display:flex;align-items:center"><h3 style="margin:0;flex:1">${I18N.t("lib.search.title")}</h3><button class="x" id="lr-x" title="${I18N.t("common.close")}" aria-label="${I18N.t("common.close")}">&times;</button></div>
      <div class="sm muted" id="lr-q" style="margin-top:4px">${EHt(q.title)}</div>
      <div class="qbar"><label>${I18N.t("lib.search.prec")} <input id="lr-prec" data-num=">0" value="${st.prec ?? ""}"></label><label>${I18N.t("lib.search.tol")} <input id="lr-tol" data-num=">0" value="${st.v}"> <select id="lr-unit"><option value="ppm">ppm</option><option value="Da">Da</option></select></label>
        <label>${I18N.t("lib.search.peaksWithin")} <input id="lr-frag" data-num=">0" value="${st.frag}"> Da</label><button id="lr-go">${I18N.t("lib.search.go")}</button><button id="lr-copy" title="${I18N.t("lib.copy.title")}">${I18N.t("lib.copy")}</button><button id="lr-xlsx">Excel</button><button id="lr-libs">${I18N.t("lib.libs")}</button><span class="sm muted" id="lr-msg"></span></div>
      <div id="lr-body"></div>`;
    d.querySelector("#lr-unit").value = st.unit;
    d.querySelector("#lr-x").onclick = () => d.close(); d.querySelector("#lr-libs").onclick = () => { open(); };
    const msg = (/** @type {string | undefined} */ t) => { d.querySelector("#lr-msg").textContent = t || ""; };
    const colHead = ["#", I18N.t("lib.col.name"), I18N.t("lib.col.entropy"), I18N.t("lib.col.cosine"), I18N.t("lib.col.shared"), I18N.t("lib.col.dprec"), "CE", I18N.t("lib.col.instrument"), I18N.t("lib.col.adduct"), I18N.t("lib.col.library"), I18N.t("lib.col.supports"), I18N.t("lib.col.stereo")];
    const rowsOf = (/** @type {Bag[]} */ rs) => rs.map((/** @type {Bag} */ r, /** @type {number} */ i) => [i + 1, r.name, r.ent, r.cos, r.shared, r.dprec, r.ce, r.inst, r.type, r.lib, r.scope?.supported_resolution || "", r.scope?.stereochemistry || ""]);
    const body = d.querySelector("#lr-body");
    const show = (/** @type {Bag} */ R) => {
      if (!R.libs) { body.innerHTML = `<p>${I18N.t("lib.loadFirst")}</p><p><button id="lr-open">${I18N.t("lib.openLibs")}</button></p>`; body.querySelector("#lr-open").onclick = () => open(); return; }
      if (!R.results.length) { body.innerHTML = `<p>${I18N.t("lib.noPrec", { tol: st.v + " " + st.unit })}</p>`; return; }
      const dp = (/** @type {Bag} */ r) => st.unit === "ppm" ? r.dprec.toFixed(1).replace(/^-0\.0$/, "0.0") + " ppm" : (r.dprec >= 0 ? "+" : "") + r.dprec.toFixed(4) + " Da";
      body.innerHTML = `<div class="tbl"><table><tr><th class="num">#</th><th>${I18N.t("lib.col.name")}</th><th class="num">${I18N.t("lib.col.entropy")}</th><th class="num">${I18N.t("lib.col.cosine")}</th><th class="num">${I18N.t("lib.col.shared")}</th><th class="num">${I18N.t("lib.col.dprecHtml")}</th><th>CE</th><th>${I18N.t("lib.col.instrument")}</th><th>${I18N.t("lib.col.adduct")}</th><th>${I18N.t("lib.col.library")}</th></tr>${R.results.map((/** @type {Bag} */ r, /** @type {number} */ i) => `<tr class="row${i === st.sel ? " sel" : ""}" tabindex="0"${i === st.sel ? ' aria-current="true"' : ""} data-i="${i}"><td class="num">${i + 1}</td><td>${EHt(r.name)}</td><td class="num">${r.ent.toFixed(3)}</td><td class="num">${r.cos.toFixed(3)}</td><td class="num">${r.shared}</td><td class="num">${dp(r)}</td><td>${EHt(r.ce)}</td><td>${EHt(r.inst)}</td><td>${EHt(r.type)}</td><td>${EHt(r.lib)}</td></tr>`).join("")}</table></div><canvas id="lr-cv"></canvas>`;
      const trs = /** @type {HTMLElement[]} */ ([...body.querySelectorAll("tr.row")]), pick = (/** @type {HTMLElement} */ tr) => { st.sel = Number(tr.dataset.i); trs.forEach(x => { x.classList.toggle("sel", x === tr); if (x === tr) x.setAttribute("aria-current", "true"); else x.removeAttribute("aria-current"); }); draw(); };
      trs.forEach((tr, i) => { tr.onclick = () => pick(tr); tr.onkeydown = e => { const n = e.key === "ArrowDown" ? trs[i + 1] : e.key === "ArrowUp" ? trs[i - 1] : tr; if (["Enter", " ", "ArrowDown", "ArrowUp"].includes(e.key)) { e.preventDefault(); if (n) { n.focus(); pick(n); } } }; });      // Enter or Space chooses; the arrows move and choose
      draw();
    };
    const draw = () => { const R = st.res; if (!R || !R.results.length) return; const cv = body.querySelector("#lr-cv"), r = R.results[st.sel]; mirror(cv, { mz: R.query.mz, it: R.query.it, hr: st.hr }, r); };
    const run = async () => {
      const num = (/** @type {string} */ id) => numIt(String(d.querySelector(id).value));
      st.prec = num("#lr-prec"); st.v = num("#lr-tol"); st.unit = d.querySelector("#lr-unit").value; st.frag = num("#lr-frag");
      st.res = null; body.replaceChildren();
      if (!(st.prec > 0) || !(st.v > 0) || !(st.frag > 0)) return msg(I18N.t("lib.checkTol"));
      msg(I18N.t("lib.searching")); const t0 = performance.now();
      try {
        st.res = await call("search", { peaks: q.peaks, prec: st.prec, pol: q.pol, tol: { v: st.v, unit: st.unit }, frag: st.frag }); st.sel = 0;
        msg(st.res.libs ? I18N.t("lib.results", { n: st.res.results.length, ms: Math.round(performance.now() - t0) }) : "");
      } catch (e_) { const e = /** @type {Lanciato} */ (e_); st.res = null; msg(I18N.t("lib.error", { message: e.message })); }
      if (st.res) show(st.res);
    };
    d.querySelector("#lr-go").onclick = run;
    d.querySelectorAll(".qbar input").forEach((/** @type {HTMLInputElement} */ i) => i.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter") { i.blur(); i.focus(); if (i.getAttribute("aria-invalid") !== "true") run(); } });   // the blur lets the gate refuse first
    const table = () => { const h = colHead, rs = st.res ? rowsOf(st.res.results) : []; return { h, rs }; };
    d.querySelector("#lr-copy").onclick = async () => {
      const { h, rs } = table(); if (!rs.length) return msg(I18N.t("lib.nothingCopy"));
      const f = (/** @type {unknown} */ v, /** @type {number} */ k) => typeof v === "number" ? String(k === 5 ? +v.toFixed(st.unit === "ppm" ? 1 : 4) : +v.toFixed(3)) : PROV.safe(String(v ?? ""));
      const tsv = PROV.tsv(h.join("\t") + "\n" + rs.map((/** @type {Bag} */ r) => r.map((/** @type {Bag} */ v, /** @type {number} */ k) => f(v, k)).join("\t")).join("\n"), { p, table: "library" });
      const html = `<table><tr>${h.map(x => `<th>${EHt(x)}</th>`).join("")}</tr>${rs.map((/** @type {Bag} */ r) => `<tr>${r.map((/** @type {Bag} */ v, /** @type {number} */ k) => `<td>${EHt(f(v, k))}</td>`).join("")}</tr>`).join("")}</table>`;
      try { await clipboardCopy({ "text/plain": tsv, "text/html": html }); msg(I18N.t("lib.copied", { n: rs.length })); } catch (e) { msg(I18N.t("lib.noCopy")); }
    };
    d.querySelector("#lr-xlsx").onclick = () => { const { h, rs } = table(); if (!rs.length) return msg(I18N.t("lib.nothingSave")); dlx((typeof plotName === "function" ? plotName(p) : I18N.t("lib.xlsx.fallback")) + I18N.t("lib.xlsx.suffix"), [{ name: I18N.t("lib.xlsx.sheet"), head: h, rows: rs, widths: [5, 30, 10, 10, 16, 14, 8, 14, 12, 20, 18, 18] }], { p, table: "library" }); };
    d._mirrorResize?.abort();
    const resize = d._mirrorResize = new AbortController();
    window.addEventListener("resize", () => { if (d.open) draw(); }, { signal: resize.signal });
    d.addEventListener("close", () => { if (!d.open) resize.abort(); }, { signal: resize.signal });
    d.showModal();
    if (st.prec) run(); else msg(I18N.t("lib.typePrec"));
  }
  // the notice for a file whose polarity has no package yet (libreria-pick.js)
  const nudge = () => import("./libreria-pick.js").then(m => m.nudge(call, open));
  // the packages without the window (libreria-prendi.js): the assistant lists and downloads them
  const prendi = () => import("./libreria-prendi.js");
  const offer = async () => (await prendi()).offer({ call, T: T() });
  const counts = async () => (await import("./libreria-pick.js")).countsOf();
  const take = async (/** @type {string[]} */ ids, /** @type {Bag} */ o) => (await prendi()).take(ids, { ...o, call, T: T() });
  return { open, addFiles, call, searchFrom, scansOf, engine, ensureCss, nudge, offer, take, counts };
};
