// @ts-check
// The overlay is lazy. Read the drag store during the event, even while the app shell is still loading.
"use strict";

/** Thermo sequence files (.sld) are no samples. One given alone opens the Sequence window (sequence-window.js); with other files or in a folder it is only kept, behind the «Sequence» button of the Files panel */
const SEQUENCES = {
  held: /** @type {Map<string, File>} */ (new Map()),
  is: (/** @type {string} */ name) => /\.sld$/i.test(name),
  /** @param {File[]} files @param {boolean} alone nothing else came with them */
  give(files, alone) {
    if (!files.length) return;
    for (const f of files) SEQUENCES.held.set(f.name, f);
    SEQUENCES.paint();
    if (alone) SEQUENCES.open(files);
  },
  /** @param {File[]} [files] every kept sequence when not given */
  open(files = [...SEQUENCES.held.values()]) { loadScript("m:sequence-window.js").then(() => /** @type {any} */ (window).SEQUENCE.open(files)).catch(() => {}); },
  paint() { const b = document.getElementById("seqtab"); if (b) b.hidden = !SEQUENCES.held.size; },
  clear() { SEQUENCES.held.clear(); SEQUENCES.paint(); },
};
/** @type {any} */ (window).SEQUENCES = SEQUENCES;
{ const b = document.getElementById("seqtab"); if (b) b.onclick = () => SEQUENCES.open(); }

/** takes the sequence files out of a list; the other files are returned */
function withoutSequences(/** @type {File[]} */ files) {
  const sld = files.filter(f => SEQUENCES.is(f.name)), rest = sld.length ? files.filter(f => !SEQUENCES.is(f.name)) : files;
  SEQUENCES.give(sld, !rest.length);
  return rest;
}

/** a saved Flow result (.flowpkg) opens in the Flow page (tpmine-loader.js listens); the other files are returned */
function withoutResults(/** @type {File[]} */ files) {
  const saved = files.find(f => /\.flowpkg$/i.test(f.name));
  if (saved) document.dispatchEvent(new CustomEvent("flowpkg", { detail: saved }));
  return saved ? files.filter(f => !/\.flowpkg$/i.test(f.name)) : files;
}

/** a structure file dropped while the Draw page is shown is drawn there, wherever it falls and also while the editor loads; the other files are returned */
function withoutStructures(/** @type {File[]} */ files) {
  const draw = /** @type {any} */ (window).TPDraw, own = (/** @type {File} */ f) => /\.(mol|sdf|sd|rxn|cdxml|cdx|ket|smi)$/i.test(f.name);
  if (!draw || !document.documentElement.classList.contains("in-draw") || !files.some(own)) return files;
  draw.files(files.filter(own)).catch(() => {});      // a start that failed has its own notice
  return files.filter(f => !own(f));
}

const DROP = (() => {
  const has = (/** @type {DragEvent} */ e) => {
    const dt = e.dataTransfer;
    return !!dt && (dt.types?.includes("Files") || [...dt.items || []].some(i => i.kind === "file") || !!dt.files?.length);
  };
  /** file handles of a picked or dropped .wiff / .wiff.scan (Chromium), by lower-case name: the folder dialog of wiff-pair.js opens in their folder */
  const handles = /** @type {Map<string, any>} */ (new Map());
  const keep = (/** @type {DataTransfer} */ dt) => { for (const i of [...dt.items || []]) { const n = i.kind === "file" && /\.wiff(\.scan)?$/i.test((i.getAsFile() || { name: "" }).name) && /** @type {any} */ (i).getAsFileSystemHandle ? i : null; if (n) /** @type {any} */ (n).getAsFileSystemHandle().then((/** @type {any} */ h) => { if (h) handles.set(h.name.toLowerCase(), h); }, () => {}); } };
  /** @type {((state: string, held?: boolean) => void) | null} */ let overlay = null;
  /** @type {((on: boolean) => void) | null} */ let active = null;
  let state = "", nativeDrag = false;
  /** @param {string} next @param {boolean} [held] the app's native drag: no dragover keeps it, only drag-leave or the drop ends it */
  const show = (next, held = false) => {
    if (overlay) overlay(next, held);
    else if (next && !state) loadScript("drop-ovunque.js").catch(() => {
      if (state === "none") window.toast(I18N.t("drop.all.none"));
      state = "";
    });
    state = next; nativeDrag = held;
  };
  // a local target only drops its own state: the page-wide overlay stays up between two parts of the window
  const release = () => { if (active) active(false); active = null; };
  const reset = () => { release(); show(""); };
  /** @param {DragEvent} e @param {boolean} anywhere */
  function take(e, anywhere) {
    const dt = e.dataTransfer;
    if (!dt || e.defaultPrevented || !has(e)) return;
    e.preventDefault(); e.stopPropagation();
    keep(dt);
    const files = withoutStructures(withoutResults(withoutSequences([...dt.files])));
    if (!files.length && [...dt.files].length) { reset(); return; }
    // CartCarica.fromDrop reads entries, not just Files: a directory's File is only a placeholder.
    const items = [...dt.items || []].filter(i => i.kind === "file").map(i => {
      const entry = i.webkitGetAsEntry?.();
      return { kind: "file", webkitGetAsEntry: () => entry };
    });
    const open = () => {
      if (CartCarica.fromDrop({ dataTransfer: { files, items } })) { if (anywhere) setView("data"); return; }
      // a drop on a data target with no file that could be a library keeps the direct upload (no script to load first)
      if (!anywhere && !files.some(f => /\.(msp|msl|mgf|jsonl|ndjson|json|txt|mzlib)$/i.test(f.name))) { upload(files, "data"); return; }
      loadScript("drop-biblioteca.js").then(() => window.DROPLIB.split(files, anywhere)).catch(() => ({ libs: [], rest: files })).then(({ libs, rest }) => {
        if (libs.length) window.DROPLIB.add(libs);
        else if (!rest.length) { show("none"); return; }
        if (!rest.length) return;
        if (!anywhere) { upload(rest, "data"); return; }
        const ext = window.LETTORI_MOD?.extensions() || [];
        const ok = rest.filter(f => /\.(mzml|mzxml|raw|wiff|scan|gz|json|zip|dam)$/i.test(f.name) || ext.some((/** @type {string} */ s) => f.name.toLowerCase().endsWith(s)));
        if (!ok.length) { show("none"); return; }
        setView("data"); upload(ok, "data");
        const n = files.length - libs.length - ok.length;
        if (n) window.toast(I18N.t(n === 1 ? "cart.ignored.one" : "cart.ignored", { n }));
      });
    };
    if (typeof upload === "function") open();
    else AVVIO.pronto().then(ready => { if (ready) open(); });
  }
  /** @param {HTMLElement} el @param {{ kind?: string, ready?: (e: DragEvent) => boolean, over?: (on: boolean) => void }} o */
  function target(el, o) {
    const ready = o.ready || (() => true), set = o.over || (on => el.classList.toggle("over", on));
    ["dragenter", "dragover"].forEach(t => el.addEventListener(t, (/** @type {DragEvent} */ e) => {
      if (e.defaultPrevented || !has(e) || !ready(e)) return;
      e.preventDefault();
      if (active !== set) { release(); active = set; set(true); }
    }, true));
    el.addEventListener("dragleave", (/** @type {DragEvent} */ e) => { if (active === set && !el.contains(/** @type {Node | null} */ (e.relatedTarget))) release(); }, true);
    el.addEventListener("drop", (/** @type {DragEvent} */ e) => { if (ready(e)) take(e, false); }, true);
  }
  // One overlay for the whole window, shown by the first dragenter and kept by every dragover under any element (internal rows and groups carry text: not files).
  // The app (shim/drop-hint.js) has no HTML drag events: the shell calls hint() when files enter and leave the window.
  const kind = () => (typeof ST !== "undefined" && ST.files?.length ? "add" : "over");
  const hint = (/** @type {boolean} */ on) => { if (on) show(kind(), true); else reset(); };
  const enter = (/** @type {DragEvent} */ e) => { if (has(e)) { e.preventDefault(); show(kind()); } };
  ["dragenter", "dragover"].forEach(t => addEventListener(/** @type {"dragover"} */ (t), enter));
  addEventListener("drop", reset, true);
  addEventListener("drop", e => {
    if (has(e)) take(e, true);
    else if (e.dataTransfer?.types?.includes("text/uri-list")) e.preventDefault();
  });
  // Safari reports no relatedTarget on any dragleave: only a pointer at the window edge (or outside it) ends the drag; the overlay's own timer covers a missed one
  addEventListener("dragleave", e => { if (!e.relatedTarget && (e.clientX <= 0 || e.clientY <= 0 || e.clientX >= innerWidth || e.clientY >= innerHeight)) reset(); });
  addEventListener("dragend", reset);
  addEventListener("keydown", e => { if (e.key === "Escape") reset(); });
  return { has, target, handles, keep, hint, take, bind: (/** @type {(state: string, held?: boolean) => void} */ render) => { overlay = render; render(state, nativeDrag); } };
})();
function openEarly(/** @type {any} what first-paint.js kept before the scripts were in */ early) {
  const el = (/** @type {string} */ id) => /** @type {HTMLInputElement} */ (document.getElementById(id));
  early.on = false;
  early.drops.splice(0).forEach((/** @type {any} */ dataTransfer) => DROP.take(/** @type {any} */ ({ dataTransfer, preventDefault() {}, stopPropagation() {} }), true));
  ["pick", "pickdir"].forEach(id => { if (el(id).files?.length) el(id).dispatchEvent(new Event("change")); });
  if (early.demo) el("demobtn").click();
}
if (/** @type {any} */ (window).MZLAB_EARLY) /** @type {any} */ (window).scriptsListed.then(() => openEarly(/** @type {any} */ (window).MZLAB_EARLY));
