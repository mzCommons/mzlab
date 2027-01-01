// @ts-strict
// The file list is the only control of what is shown: the box = the file is drawn, a click on the row = the active file (spectrum, scans, arrows),
// Ctrl / Cmd + click = adds or removes the file, a double click on the name = only this file, Shift + click on a box = a range of boxes. (renderFileList in explore.js calls bindListaFile)
// name, colour, group, visibility and order of the files are one undoable action (commands.js): the snapshot is the list of all the files
// the box of a file row is drawn in the colour of its trace: the tick takes black or white, whichever reads better on it
const fcOn = (/** @type {string} */ c) => { const m = /^#([0-9a-f]{6})$/i.exec(c); if (!m) return "#fff"; const v = [0, 2, 4].map(i => { const x = parseInt(m[1].slice(i, i + 2), 16) / 255; return x <= .03928 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4; }); return .2126 * v[0] + .7152 * v[1] + .0722 * v[2] > .35 ? "#000" : "#fff"; };
COMMANDS.handler("files.view", {
  // the panels are part of the snapshot: hiding a file closes the panels that only showed it, and the undo opens them again
  read: () => JSON.stringify({ f: E.files.map((/** @type {any} */ f) => [f.file, !!f.vis, f.label, f.color, !!f.colorSet, f.ugrp ?? null]), u: [E.ugBy ?? null, E.ugOrder ?? null, window.GROUPS?.stg() ?? null, E.ugNone ?? null, ST.order ?? null],
    p: E.panels.map((/** @type {any} */ q) => [q.id, panelRec(q), { link: q.link, src: q.src, dda: q.dda, dock: q.dock, duo: q.duo, fill: q._fill }]) }),
  apply: (_p, snap) => {
    const { f: rows, p: panels, u } = JSON.parse(snap); [E.ugBy, E.ugOrder] = u || []; E.ugNone = u?.[3] ?? undefined; window.GROUPS?.stg(u?.[2] ?? null); if (JSON.stringify(u?.[4] ?? null) !== JSON.stringify(ST.order ?? null)) { ST.order = u?.[4] ?? undefined; sortFiles(); renderFiles(); }
    rows.forEach((/** @type {any[]} */ [file, vis, label, color, colorSet, ugrp]) => { const f = E.files.find((/** @type {any} */ x) => x.file === file); if (f) Object.assign(f, { vis, label, color, colorSet, ugrp: ugrp || undefined }); });
    rows.map((/** @type {any[]} */ r) => r[0]).filter((/** @type {string} */ n) => E.files.some((/** @type {any} */ f) => f.file === n)).forEach((/** @type {string} */ n, /** @type {number} */ i) => {      // the order back, one move at a time (reorderFiles renumbers the panels)
      if (E.files[i].file !== n) { const j = E.files.findIndex((/** @type {any} */ f) => f.file === n); reorderFiles(E.files[j].k, E.files[i].k, true); }
    });
    HIDDEN.keep(cleanupOrphanPanels);
    const id = (/** @type {number} */ was) => HISTORY ? HISTORY.idNow(was) : was;      // closed and opened again since this step: the panel of now, not a second copy
    const kept = new Set(panels.map((/** @type {any[]} */ [was]) => id(was))); E.panels.filter((/** @type {any} */ q) => q._fill && !kept.has(q.id)).forEach((/** @type {any} */ q) => closePanel(q));      // the layout that filled the empty page (fileTicks)
    const left = (/** @type {string} */ n) => !E.files.some((/** @type {any} */ f) => f.file === n && !f.gone);      // out of the session since this step: its panels stay closed, not empty nor on another file
    let made = false;
    panels.forEach((/** @type {any[]} */ [was, rec]) => {
      const live = E.panels.find((/** @type {any} */ q) => q.id === id(was));
      if (!live) { if (!/^(spec|map)$/.test(rec.type) || !rec.k || !left(rec.k)) { reopenAs(was, rec); made = true; } return; }
      const k = E.files.findIndex((/** @type {any} */ f) => f.file === rec.k); if (rec.k && k >= 0 && live.k !== k) live.k = k;      // a spectrum that moved to another file comes back
    });
    panels.forEach((/** @type {any[]} */ [was, , rel]) => { const q = rel.fill && E.panels.find((/** @type {any} */ x) => x.id === id(was)); if (q) q._fill = true; });
    if (made && rows.some((/** @type {any[]} */ [n]) => left(n))) HIDDEN.keep(cleanupOrphanPanels);
    if (made) placesBack(panels.map((/** @type {any[]} */ [was, rec, rel]) => [was, rec.y, rec.riga, rec.quota, PANEL_REL.map(k => rel[k] ?? null)]));      // the others moved up meanwhile
    relayout(); fitHost(); renderFileList(); renderNav(); redrawAll();
  },
});
/** @param {() => void} fn */
const fileViewNow = fn => { const had = E.files.filter(f => f.vis); HIDDEN.keep(() => { fn(); ESP.unici(new Set(had.map(f => f.k))); cleanupOrphanPanels(); }); HIDDEN.back(); };
/** @param {() => void} fn */
const fileViewDo = fn => COMMANDS.run("files.view", COMMANDS.GLOBAL, () => fileViewNow(fn));   // the panels follow the ticks in the same undo step; two files of a never-overlaid type (MS2) are never ticked together
/** The boxes of the list: a ticked file is never left with an empty page. When no panel is open (all closed by hand, or gone with the file just unticked) the starting layout opens, in the same undo step. @param {() => void} fn */
const fileTicks = fn => COMMANDS.run("files.view", COMMANDS.GLOBAL, () => { fileViewNow(fn); if (E.panels.length || !E.files.some(f => f.vis && !f.gone)) return; ensureLayout(); E.panels.forEach(q => { /** @type {any} */ (q)._fill = true; }); });
/** These entries and the other parts of their files: a file with MS1 and MS2 is shown or hidden whole. @param {any[]} fs @returns {any[]} */
const withParts = fs => { const names = new Set(fs.map(f => fileBase(f.file))); return E.files.filter(f => names.has(fileBase(f.file))); };
const setVisOf = (/** @type {any[]} */ fs, /** @type {boolean} */ on) => {
  fileTicks(() => withParts(fs).forEach(g => { g.vis = on; }));
  if (!on) cleanupOrphanPanels(); else if (lrTog()) ensureLayout();
  renderFileList.now(); renderNav(); redrawAll(); uiSave();
};
/** The box of a group with only some files shown is neither on nor off: a closed group says it too. @param {any} x */
const groupBox = x => { x.indeterminate = !x.checked && E.files.some(f => !f.gone && f.vis && grpOf(f) === x.dataset.g); };
/** Toggle one file checkbox in place (row, siblings, enclosing group checkbox, plots); falls back to a full redraw when other rows or panels change. @param {CampoDati} x */
function toggleFileBox(x) {
  const f0 = E.files[+x.dataset.k]; if (!f0) return;
  const sibs = sibsOf(f0), sibSet = new Set(sibs), prev = E.files.map(f => !!f.vis), prevP = E.panels.length;
  fileTicks(() => sibs.forEach(f => { f.vis = x.checked; }));
  if (!x.checked) cleanupOrphanPanels(); else if (lrTog() || ESP.traces(f0)) ensureLayout();
  syncBrowse();      // first of all: the active file may be another one now, and the picker and its row say it
  if (E.files.some((f, i) => !sibSet.has(f) && !!f.vis !== prev[i]) || sibs.some(f => f.precursors?.length) || ((lrTog() || ESP.traces(f0)) && E.panels.length !== prevP)) { renderFileList.now(); renderNav(); redrawAll(); uiSave(); return; }
  const host = Q("#flst"), grps = new Set();
  sibs.forEach(f => { const c = /** @type {HTMLInputElement | null} */ (host?.querySelector(`input[data-k="${f.k}"]`)); if (c) { c.checked = !!f.vis; const g = c.closest(".grp-files"); if (g) grps.add(g); } });
  grps.forEach(grp => { const all = /** @type {HTMLInputElement | null} */ (grp.previousElementSibling?.querySelector(".gall")); if (all) { const bs = grp.querySelectorAll("input[data-k]"); all.checked = bs.length > 0 && [...bs].every(b => /** @type {HTMLInputElement} */ (b).checked); groupBox(all); } });
  renderNav();
  host?.querySelectorAll(".fl[data-k]").forEach(el => { const on = /** @type {HTMLElement} */ (el).dataset.k === String(E.cur); if (el.classList.contains("cur") !== on) { el.classList.toggle("cur", on); if (on) el.setAttribute("aria-current", "true"); else el.removeAttribute("aria-current"); } });
  syncWorkEmpty(); redrawAll(); uiSave();      // no «filelist»: the list has the same files; who reads the ticks follows the change of the box
}
// "show only this file" also goes to the tab of the file, opens its panels and frees the zoom: all of it is one step
COMMANDS.handler("files.solo", {
  read: () => JSON.stringify([COMMANDS.handlerOf("files.view").read(COMMANDS.GLOBAL), E.tab, E.files[E.cur]?.file ?? null]),
  apply: (_p, snap) => {
    const [view, tab, cur] = JSON.parse(snap), then = new Map(JSON.parse(view).p.map((/** @type {any[]} */ [id, rec]) => [id, rec]));
    COMMANDS.restore("files.view", COMMANDS.GLOBAL, view); if (tab !== E.tab) setTab(tab, false, "undo");
    const k = E.files.findIndex((/** @type {any} */ f) => f.file === cur && !f.gone); if (k >= 0) STATO.file(k, "file");
    const kept = new Map([...then].map(([id, rec]) => [HISTORY ? HISTORY.idNow(id) : id, rec]));
    E.panels.slice().forEach((/** @type {any} */ q) => { const rec = kept.get(q.id); if (!rec) closePanel(q); else { q.zoom = rec.zoom ?? null; q.zoomY = rec.zoomY ?? null; } });
    relayout(); fitHost(); renderFileList.now(); renderNav(); redrawAll();
  },
});
function soloFile(/** @type {any} */ f0) {
  if (!f0) return;
  COMMANDS.run("files.solo", COMMANDS.GLOBAL, () => soloNow(f0));
}
function soloNow(/** @type {any} */ f0) {
  fileViewNow(() => { E.files.forEach(f => { f.vis = false; }); sibsOf(f0).forEach(f => { f.vis = true; }); });
  // the panels area shows before the layout is built, so the panels take its real width (not the estimate of hostWidth)
  syncWork();
  STATO.file(f0.k, "file"); if (f0.kind !== E.tab) setTab(f0.kind, false, "file");
  cleanupOrphanPanels(); ensureLayout(); ms2Follow(f0); renderFileList.now(); renderNav(); redrawAll(); uiSave(); scrollToBlock(f0.kind);
}
// The three steps of taking one file out: take (hide it), back (undo) and free (release its copy in OPFS and its indexes, only in the browser, when the notice closes without an undo).
function fileRemoval(/** @type {any} */ f) {
  const me = {};      // the removal the file is out for (f.out): the timer of an older one, ended by adding the file back, must not free it
  // the panels and the current file are kept as objects, not indexes: a file freed meanwhile shifts the indexes (reindexAfterFree)
  const was = { vis: f.vis, cur: E.cur === f.k, ps: E.panels.filter(q => q.k === f.k && q.type !== "xic") };
  const src = (/** @type {any} */ g) => (g.file || "").split("#")[0];
  const next = (/** @type {any[]} */ l) => { const o = l.filter(x => x.k !== f.k); return o.find(x => x.vis) || o[0]; };      // the file that takes the place: a shown one, a hidden one would close the panel
  const show = () => {
    paintFiles(); renderFileList.now(); renderNav();
    // @ts-ignore toolbar() is also window.toolbar (a BarProp) for lib.dom
    toolbar(); E.panels.forEach(ctl); redrawAll(); uiSave();
  };
  // the row of the loading table says whether the file is in the session: unticked while no sample of its source is open (as the tick itself does)
  const syncRow = (/** @type {boolean} */ quiet) => {
    const r = ST.files.find((/** @type {any} */ x) => x.name === src(f));
    if (r) { r.use = E.files.some(g => !g.gone && src(g) === src(f)); if (!quiet) renderFiles(); }
  };
  let panels = /** @type {ReturnType<typeof filePanelUndo> | null} */ (null), held = () => {};
  // quiet: one of a batch (removeAllFiles) whose last step repaints; every repaint draws the whole list, so one per file made a batch quadratic
  const take = (quiet = false, batch = /** @type {{panels?:ReturnType<typeof filePanelUndo>, open?:ReturnType<typeof HIDDEN.snap>}} */ ({})) => {
    panels = batch.panels ??= filePanelUndo(); const open = batch.open ??= HIDDEN.snap();
    held(); held = undoHeld(src(f));
    f.gone = true; f.out = me; f.vis = false; if (window.MAPPA) MAPPA.dropFile(f.k);
    CONVROWS.dropEnded(src(f)); syncRow(quiet);
    E.panels.filter(q => q.k === f.k && q.type !== "xic").forEach(q => { const o = next(tabFiles(q.tab)); if (o) q.k = o.k; });
    if (E.cur === f.k) STATO.file((next(tabFiles()) || { k: 0 }).k, "file-removed");
    // a panel left with no file of its tab closes (the undo opens it again)
    cleanupOrphanPanels();
    panels.removed();
    if (!quiet) { HIDDEN.wait(open); panels.refill(); }
    if (!quiet) show();
  };
  const back = (quiet = false) => {
    held(); f.gone = false; f.vis = was.vis; was.ps.forEach(q => { if (E.panels.includes(q)) q.k = f.k; });
    syncRow(quiet);
    if (was.cur) STATO.file(f.k, "file-restored");
    panels?.restore(); panels = null;
    if (!quiet) show();
  };
  const free = (quiet = false) => {
    if (!(window.MZLAB_BROWSER && f.gone && f.out === me && !E.files.some(g => g !== f && !g.gone && src(g) === src(f)))) { held(); return Promise.resolve(); }
    f.freeing = true;
    return post("api/remove", { name: src(f) }).then((/** @type {any} */ j) => { mergeFiles(j.files || []); if (!quiet) renderFiles(); }).catch(() => { f.freeing = false; /* not in the browser store: nothing to free */ }).finally(held);
  };
  return { take, back, free };
}
let _reindex = Promise.resolve();
let _freed = Promise.resolve();
/** Runs the free of a removal whose undo has expired. upload() waits for it (filesFreed): a file added in that moment would take back the copy that is going away. @param {() => Promise<any>} fn */
const freeRemoved = fn => { const go = fn().then(reindexAfterFree); return _freed = Promise.all([_freed, go]).then(() => {}, () => {}); };
const filesFreed = () => _freed;
/** api/remove takes the file out of the engine session, whose indexes shift: the entries of E.files (the same objects, so another removal still waiting for its undo keeps working) take the new indexes and every panel index follows its file name, as bootSession0 does for a new session. One at a time, so two frees never apply an older session over a newer one. */
function reindexAfterFree() {
  const one = async () => {
    const sess = (await J("api/session")).session || [], oldNames = E.files.map(g => g.file), by = new Map(E.files.map(g => [g.file, g]));
    const files = sess.map((/** @type {any} */ s) => by.get(s.file));
    if (files.some((/** @type {any} */ g) => !g)) return bootSession();
    if (files.length === E.files.length && files.every((/** @type {any} */ g, /** @type {number} */ k) => g.k === k)) return;
    files.forEach((/** @type {any} */ g, /** @type {number} */ k) => { g.k = k; });
    S.sess = sess; E.files = files; E.key = JSON.stringify(sess.map((/** @type {any} */ s) => s.file));
    FILEMEM.forget(); FILEIDX.follow(oldNames, files); HIDDEN.freed(new Set(oldNames.filter((/** @type {string} */ n) => !files.some((/** @type {any} */ g) => g.file === n))));
    paintFiles(); renderFileList.now(); renderNav();
    // @ts-ignore toolbar() is also window.toolbar (a BarProp) for lib.dom
    toolbar(); E.panels.forEach(ctl); redrawAll(); uiSave();
  };
  return (_reindex = _reindex.then(one, one));
}
/** Removes a file from the session; no question: «Removed · Undo» takes it back (the stack of history.js). In the browser the copy in OPFS and its derived indexes are freed when the notice has closed without an undo (a shared source, like a .wiff with several samples, stays while another sample uses it). */
function removeFile(/** @type {any} */ f) {
  const r = fileRemoval(f); r.take();
  // no `tab`: the list holds the files of every tab, so the removal is undone from whichever tab is on screen
  if (HISTORY) HISTORY.removed({ what: f.label, data: f.label, undo: r.back, redo: r.take, expires: window.MZLAB_BROWSER ? () => freeRemoved(r.free) : null });
  else r.free();
}
/** The rows of the loading table that are read but not open: waiting in the queue of OPENNOW, set aside («Choose», ×) or of the other world. */
const unopenedRows = () => ST.files.filter((/** @type {FileRiga} */ r) => !OPENNOW.isOpen(r.name) && !E.files.some(g => g.gone && (g.file || "").split("#")[0] === r.name));
/** «Remove all» on such a row: without it the copy, the index and the row stay, and the queue opens the file after the removal. Same three steps as fileRemoval. */
function rowRemoval(/** @type {FileRiga} */ r0) {
  const name = r0.name, was = { use: r0.use, held: OPENNOW.held(name) }, row = () => ST.files.find((/** @type {FileRiga} */ x) => x.name === name);
  let undone = false, /** @type {any[]} */ late = [];
  // the batch repaints once (removeAllFiles): the `quiet` flag of fileRemoval has nothing to skip here
  const take = (_quiet = false) => {
    undone = false; OPENNOW.hold([name]); CONVROWS.dropEnded(name);
    // the file being opened at this moment still opens: it joins the removal when it lands
    OPENNOW.idle().then(() => { if (undone) return; late = E.files.filter(g => !g.gone && (g.file || "").split("#")[0] === name).map(fileRemoval); late.forEach((x, i) => x.take(i < late.length - 1)); });
  };
  const back = (_quiet = false) => {
    undone = true; [...late].reverse().forEach(x => x.back()); late = [];
    const r = row(); if (!r || was.held) return;
    if (OPENNOW.release(name)) r.use = was.use; else if (was.use && !OPENNOW.isOpen(name)) OPENNOW.tick(r, true);      // a name still queued must not be queued twice
  };
  // after the queue: an opening slower than the window of Undo lands first, and is freed as one of `late`
  const free = (_quiet = false) => OPENNOW.idle().then(() => {
    if (undone) return;
    if (late.length) return Promise.all(late.map(x => x.free(true)));
    if (!window.MZLAB_BROWSER || !row() || OPENNOW.isOpen(name)) return;
    return post("api/remove", { name }).then((/** @type {any} */ j) => mergeFiles(j.files || [])).catch((/** @type {any} */ e) => console.warn("remove", name, e));
  });
  return { take, back, free };
}
/** The × of a row of the loading table: the same path as the × of the side panel. A source with open samples goes through removeFile (one sample) or removeAllFiles (several, one Undo); a row read but not open goes through rowRemoval, with its own Undo. */
function removeSourceRow(/** @type {FileRiga} */ r) {
  const open = E.files.filter(g => !g.gone && (g.file || "").split("#")[0] === r.name);
  if (open.length === 1) return removeFile(open[0]);
  if (open.length > 1) return removeAllFiles(open, r.name);
  const x = rowRemoval(r); x.take();
  if (HISTORY) HISTORY.removed({ what: r.name, data: r.name, undo: x.back, redo: x.take, expires: window.MZLAB_BROWSER ? () => freeRemoved(x.free) : null });
  else x.free();
  renderFiles();
}
/** Removes every file of the list (or of `fs`, a user group named `what`) with ONE «Removed · Undo» entry that takes them all back (same mechanism as removeFile). The whole list also takes the rows read but not open (rowRemoval). */
function removeAllFiles(/** @type {any[] | null} */ fs = null, /** @type {string | null} */ what = null) {
  const rows = fs ? [] : unopenedRows().map(rowRemoval);
  const files = (fs || E.files.filter(f => !f.gone)).map(fileRemoval);
  const rs = rows.concat(files); if (!rs.length) return;      // the rows first: the last step repaints
  // the whole list: the summary of the loading goes too (its failed and cancelled lines have no row to remove)
  if (!fs) { CONVROWS.clearDone(); if (typeof SEQUENCES !== "undefined") SEQUENCES.clear(); }
  const take = () => {
    rows.forEach((r, i) => r.take(i < rs.length - 1));
    const batch = {};
    files.forEach((r, i) => r.take(i < files.length - 1, batch));
    if (!files.length) renderFiles();
  };
  take();
  // removed from a hidden side bar (palette, shortcut): bring it back so the notice and the empty list are in view
  if (window.BARRA && BARRA.isDataView() && !BARRA.open) BARRA.show("file");
  const undo = () => [...rs].reverse().forEach((r, i) => r.back(i < rs.length - 1));      // only the last step repaints
  if (HISTORY) HISTORY.removed({ what: what ?? I18N.t("files.removeAll.what", { n: rs.length }), data: String(rs.length), undo, redo: take, expires: window.MZLAB_BROWSER ? () => freeRemoved(() => Promise.all(rs.map(r => r.free(true))).then(() => renderFiles())) : null });
  else rs.forEach(r => r.free());
}
/** The × of a row: a file listed as one row (DDA, DIA) goes with all its parts, one Undo for them. */
function removeRow(/** @type {any} */ f) {
  const fs = oneRow(f) ? sibsOf(f).filter(g => !g.gone && oneRow(g)) : [f];
  if (fs.length > 1) removeAllFiles(fs, noPart(f.label)); else removeFile(f);
}
let _lastBox = /** @type {number | null} */ (null);
function boxRange(/** @type {HTMLInputElement} */ x, /** @type {MouseEvent} */ e) {
  const all = /** @type {HTMLInputElement[]} */ ([...Q("#flst").querySelectorAll(".fl:not(.pr) > input[data-k]")]), i = all.indexOf(x), j = all.findIndex(b => +(b.dataset.k || -1) === _lastBox);
  _lastBox = +(x.dataset.k || -1);
  if (!e.shiftKey || j < 0 || i < 0) return false;
  setVisOf(all.slice(Math.min(i, j), Math.max(i, j) + 1).map(b => E.files[+(b.dataset.k || 0)]), x.checked); return true;
}
let dn = -1e4, c1 = /** @type {any} */ (null);   // bindListaFile runs after every render: the double click state lives outside it
function bindListaFile() {
  const L = Q("#flst"), fileOf = (/** @type {EventTarget | null} */ t, /** @type {string} */ sel) => { const nm = /** @type {HTMLElement | null} */ (/** @type {Element} */ (t).closest(sel)); return nm ? E.files[+(nm.dataset.k || 0)] : null; };
  // the × of a row: removes the file (Undo within 6 s)
  if (!L.dataset.cap) L.addEventListener("click", e => {
    const x = /** @type {HTMLElement | null} */ (/** @type {Element} */ (e.target).closest(".fl-x")); if (!x) return;
    e.stopPropagation(); e.preventDefault(); const g = E.files[+(x.dataset.rm || -1)]; if (g && !g.gone) removeRow(g);
  }, true);
  // when the click pair did the double click itself: the native dblclick that may follow is ignored
  L.ondblclick = e => {
    if (e.type === "dblclick" && e.timeStamp - dn < 600) return;      // only the native one: a click pair that does it itself is never blocked by the one before
    const f = fileOf(e.target, ".fl:not(.pr) .nm"); if (f) { if (lrTog()) soloFile(f); else renameFile(f); } };
  // click 1 may rebuild the rows (a hidden file is shown): the browser then sends no dblclick, so the second click on the same name does it
  if (!L.dataset.cap) L.addEventListener("click", e => {
    const el = /** @type {Element} */ (e.target).closest(".fl:not(.pr) .nm"), p = c1; c1 = !el || e.ctrlKey || e.metaKey || e.shiftKey ? null : { el, k: fileOf(el, ".nm")?.k, t: e.timeStamp };
    if (p && c1 && !p.el.isConnected && p.k === c1.k && c1.t - p.t < 400) { c1 = null; e.stopPropagation(); L.ondblclick?.(e); dn = e.timeStamp; }
  }, true);
  // Ctrl / Cmd + click on a row (not on a box): adds the file to the visible ones or takes it away, the active file does not change
  if (!L.dataset.cap) L.addEventListener("click", e => {
    const row = /** @type {Element} */ (e.target).closest(".fl:not(.pr)");
    if (!(e.ctrlKey || e.metaKey) || !lrTog() || !row || /** @type {Element} */ (e.target).closest("input,button.mk")) return;
    const f = fileOf(row.querySelector(".nm"), ".nm"); if (f) { e.stopPropagation(); setVisOf([f], !f.vis); }
  }, true);
  // the keyboard way to the right-click menus of a row or of a user group header (WCAG 2.1.1); F2 renames a user group
  if (!L.dataset.cap) L.addEventListener("keydown", e => {
    const t = /** @type {HTMLElement} */ (e.target), hd = /** @type {HTMLElement | null} */ (t.closest(".fgh[data-ug]")), row = t.closest(".fl:not(.pr)");
    if (!(e.key === "ContextMenu" || e.key === "F10" && e.shiftKey || e.key === "F2" && hd) || !(hd || row)) return;
    e.preventDefault(); e.stopPropagation();
    if (hd && e.key === "F2") { renameGroup(hd.dataset.ug || ""); return; }
    const r = t.getBoundingClientRect(), ev = { preventDefault() { /* already done */ }, stopPropagation() { /* already done */ }, clientX: r.left, clientY: r.bottom, kbd: true };
    if (hd) groupCtx(ev, hd.dataset.ug || ""); else fileCtx(ev, fileOf(row?.querySelector(".nm") || null, ".nm"));
  });
  // Ctrl+Shift+↑/↓ on a row moves its file (and the ticked ones) to the previous / next group (WCAG 2.5.7: the keyboard way of the drag)
  if (!L.dataset.cap) L.addEventListener("keydown", e => {
    const row = /** @type {HTMLElement} */ (e.target).closest(".fl:not(.pr)");
    if (!row || !(e.ctrlKey || e.metaKey) || !e.shiftKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault(); e.stopPropagation(); loadScript("groups-dnd.js").then(() => GDND.step(row, e.key === "ArrowDown" ? 1 : -1));
  });
  L.dataset.cap = "1";
  const by = document.getElementById("sb-by"); if (by && !by.onclick) by.onclick = () => loadScript("groups.js").then(() => loadScript("groups-for.js")).then(() => GROUPSFOR.open());
  // a user group header: its menu; a double click renames it (the first click folds and redraws the list, so the second click, not dblclick, carries it)
  L.querySelectorAll(".fgh[data-ug]").forEach(x => {
    const el = /** @type {HTMLElement} */ (x), fold = el.onclick, n = el.dataset.ug || "";
    el.oncontextmenu = e => groupCtx(e, n);
    el.onclick = e => { fold?.call(el, e); if (e.detail === 2 && !/** @type {Element} */ (e.target).closest("input")) renameGroup(n); };
  });
  L.querySelectorAll(".fl:not(.pr) > input[data-k]").forEach(x => { x.onclick = e => { if (boxRange(/** @type {HTMLInputElement} */ (x), e)) e.stopPropagation(); }; });
}

// The file list is the only control of what is shown: E.browse is not a mode the student sets but follows from it. With ONE file ticked in the tab the graphs follow it
// (and it is the active file); with several they are overlaid and the active file (E.cur) drives the spectrum, the scans and the arrows; E.cur is always one of the ticked files.
function syncBrowse() {
  const tf = tabFiles(), v = tf.filter(f => f.vis);
  E.browse = v.length === 1 || tf.length === 1;
  const act = v.length === 1 ? v[0] : tf.length === 1 ? tf[0] : v.find(f => f.k === E.cur) || v[0];
  if (act && act.k !== E.cur) STATO.file(act.k, "browse");
  paintScanOf();
}
/** Secondary label in the header of a spectrum that follows a chromatogram: whose scan it is, when several files are overlaid (the chromatogram title never names a file). */
function paintScanOf() {
  E.panels.forEach(q => {
    if (!q.el) return;
    q.el.querySelectorAll(".pscan").forEach(x => x.remove());
    const f = E.files[q.k];
    if (q.type !== "spec" || !q.link || q.all || !f || tabFiles(q.tab || E.tab).filter(g => g.vis).length < 2) return;
    const t = document.createElement("span"); t.className = "pscan"; t.textContent = I18N.t("panel.scanOf", { f: f.label });
    (q.el.querySelector(".ppair") || q.el.querySelector(".pnum") || q.el.firstChild)?.after(t);
  });
}
/** A click on a trace of overlaid chromatograms makes that file the active one (the spectrum and the scans are then its own). */
function pickTrace(/** @type {Pannello} */ p, /** @type {number} */ x, /** @type {number} */ py) {
  const a = p._a; if (!a || !a.sr || a.sr.length < 2 || a.cas || a.stk) return;
  let best = null, bd = 14;
  a.sr.forEach(r => { const f = E.files[r.k]; if (!f || !scanFiles([f]).length || !f.vis) return; const d = Math.abs(a.Y(r.ys[nearIdx(r.x, x)]) - py); if (d < bd) { bd = d; best = r.k; } });
  if (best != null && best !== E.cur) { E.panels.forEach(s => { if (s.type === "spec" && s.link === p.id) s.kSet = false; }); STATO.file(best, "file"); renderFileList.now(); renderNav(); uiSave(); }
}
/** Makes file k the active one (ticked if it was not); with one file shown, the new one replaces it (the arrows and the chooser of the bar). */
function activeFile(k) {
  const f = E.files[k]; if (!f) return;
  const was = E.cur; if (was !== k) E.panels.forEach(q => { if (q.ints && q.ints.length && !ESP.mrm(q)) q._carry = { from: was, to: k }; });      // the integrations follow to the new file (INTBASE.carry)
  const alone = E.browse; if (alone) withParts(tabFiles(f.kind)).forEach(g => { g.vis = false; });
  sibsOf(f).forEach(g => { g.vis = true; }); STATO.file(f.k, "file"); syncWork();
  followSpectra(f);
  if (f.kind !== E.tab) setTab(f.kind, false, "file");
  HIDDEN.keep(cleanupOrphanPanels); HIDDEN.back(); ensureLayout(); renderFileList.now(); renderNav(); redrawAll(); uiSave();
}
/** ‹ ›: the next file of the tab, among the ticked ones when several are shown. */
function goFile(d) {
  const tf = tabFiles(), v = tf.filter(f => f.vis), ring = v.length > 1 ? v : tf; if (tf.length < 2) return;
  activeFile(ring[(Math.max(0, ring.findIndex(f => f.k === E.cur)) + d + ring.length) % ring.length].k);
}
/** Old sessions saved the mode «only the selected»: the same view is one ticked file per type, the one that was current. */
function migrateBrowse(/** @type {any} */ u) {
  if (!u.browse) return;
  const keep = new Set(Object.values(E.curBy || {}).concat(u.cur || 0));
  E.files.forEach(f => { if (f.vis && !keep.has(f.k) && E.files.some(g => g.kind === f.kind && keep.has(g.k) && g.vis)) f.vis = false; });
}

// user groups (both worlds): «Group files» puts the ticked files into a new «Group N» at once, renamed later from its header; a file is in one user group
// at most and the group takes the place of its automatic header (Full Scan, MS2...). The group is the field `ugrp` of the files (session, undo of files.view).
// the files of the side list: the bench lists only the experiments with spectra (its MRM files have their own list)
const flSide = () => E.files.filter(x => !x.gone && (lrTog() || ESP.voce(x.kind)?.spettri !== false));
const ugFiles = (/** @type {string} */ n) => E.files.filter(x => !x.gone && x.ugrp === n);
const ugSet = (/** @type {any[]} */ fs, /** @type {string} */ v) => { fileViewDo(() => { fs.forEach(x => { x.ugrp = v || undefined; }); E.ugBy = { by: "custom" }; }); renderFileList.now(); uiSave(); };
// the physical files ticked in the list (a DDA file brings both its parts)
const ugBases = () => new Set(flSide().filter(x => x.vis).map(x => fileBase(x.file)));
function groupFiles() {
  const used = new Set(E.files.map(x => x.ugrp)); let n = 1;
  while (used.has(I18N.t("files.ugrp.name", { n }))) n++;
  loadScript("groups.js").then(() => GROUPS.set([...ugBases()], I18N.t("files.ugrp.name", { n }), "new"));
}
/** True when the list has user groups and every one is a single file: their headers (a count of 1 each) are left out. @param {{ g: string, fs: any[] }[]} groups */
const ugFlat = groups => (E.ugBy && E.ugBy.by === "flat") || groups.some(G => G.g.startsWith("u:")) && groups.every(G => !G.g.startsWith("u:") || G.fs.length < 2);
// experiment types in the catalogue order; «None» = one headerless group
function ugArrange(/** @type {{ g: string, fs: any[] }[]} */ groups) {
  const at = (/** @type {{ g: string, fs: any[] }} */ G) => (ESP.voce(G.g.startsWith("hr.") ? G.g.slice(3) : G.fs[0].kind) || { ordine: 99 }).ordine, slots = groups.map((G, j) => G.g[0] == "u" ? -1 : j).filter(j => j >= 0), ts = slots.map(j => groups[j]).sort((a, b) => at(a) - at(b));
  slots.forEach((j, i) => { groups[j] = ts[i]; });
  if (E.ugBy && E.ugBy.by === "flat") groups.splice(0, groups.length, { g: "u:", fs: groups.flatMap(G => G.fs) });
}
/** «Group by» is shown only while some grouping gives a group of 2+ files (one the list already has, or a variable of the names); the chosen key stays and applies again when it is useful. */
let _byTick = 0;
function syncGroupBy() {
  const by = document.getElementById("sb-by"); if (!by) return;
  const my = ++_byTick, show = (/** @type {boolean} */ on) => { if (my !== _byTick || by.hidden === !on) return; by.hidden = !on; if (!on) window.GROUPSFOR?.close(false); };
  if (new Set(flSide().map((/** @type {any} */ f) => fileBase(f.file))).size < 2) return show(false);
  loadScript("groups.js").then(() => GROUPS.useful()).then(show);
}
// rename and ungroup also reach the labels of the loading table's rows: groups.js writes both
const renameGroup = (/** @type {string} */ n) => loadScript("groups.js").then(() => GROUPS.rename(n));
function groupCtx(/** @type {any} */ e, /** @type {string} */ n) {
  e.stopPropagation();
  menu(e, [{ label: I18N.t("files.ctx.rename"), fn: () => renameGroup(n) }, { label: I18N.t("files.ctx.ungroup"), fn: () => loadScript("groups.js").then(() => GROUPS.ungroup(n)) }, "-", { label: I18N.t("files.ctx.removeGroup"), fn: () => removeAllFiles(ugFiles(n), n) }]);
}
/** Header of a user group: the markup of the automatic headers of renderFileList, plus the name for its menu (right click, Menu key, Shift+F10) and rename (double click, F2). */
function ugHead(/** @type {{ g: string, fs: any[] }} */ G, /** @type {boolean} */ open) {
  const n = G.g.slice(2);
  return `<div class="fgh" data-gt="${EH(G.g)}" data-ug="${EH(n)}" style="cursor:pointer"><input type="checkbox" class="gall" data-g="${EH(G.g)}" ${G.fs.every(f => f.vis) ? "checked" : ""} title="${I18N.t("files.showHideGroup")}" aria-label="${I18N.t("files.showHideGroup")}"><span class="chv${open ? " on" : ""}" role="button" tabindex="0" aria-expanded="${open}" aria-label="${EH(I18N.t("files.ugrp.toggle", { g: n }))}"></span><span>${EH(n)}</span><em>${G.fs.length}</em></div>`;
}
/** Side bar width that holds the longest file name (label + box, colour square and padding); the default width when no file is open. */
const _nameW = { font: "", nmFont: "", key: "", loads: 0, w: /** @type {Map<string, number>} */ (new Map()) };      // the measured names, for the font they were measured in
let _nameCtx = /** @type {CanvasRenderingContext2D | null} */ (null);
globalThis.document?.fonts?.addEventListener?.("loadingdone", () => { _nameW.loads++; _nameW.w.clear(); });
/** What the font of the names depends on: the text size of Settings, the window (CSS of narrow screens), the fonts loaded. The same key: a width measured before still holds. */
const fontKey = () => `${/** @type {any} */ (window).QTZ || 1}|${innerWidth}|${_nameW.loads}`;
function namesWidth(/** @type {number} */ dflt) {
  let n = 0, best = 0; for (let i = 0; i < E.files.length; i++) if (!E.files[i].gone) n++;
  const open = !n && S.opening ? ST.files.filter(usable) : null;
  if (!n && !open?.length) return dflt;
  const g = (_nameCtx ||= /** @type {CanvasRenderingContext2D} */ (document.createElement("canvas").getContext("2d")));
  const key = fontKey(), nm = _nameW.key === key ? null : document.querySelector("#flst .nm");      // one reading of the style for each key: it makes the page lay out every row
  if (nm) { _nameW.key = key; _nameW.nmFont = getComputedStyle(nm).font; }
  g.font = _nameW.nmFont || "600 13px system-ui, sans-serif";
  if (_nameW.font !== g.font) { _nameW.font = g.font; _nameW.w.clear(); }
  const take = (/** @type {string} */ s) => { let w = _nameW.w.get(s); if (w === undefined) _nameW.w.set(s, w = g.measureText(s).width); if (w > best) best = w; };
  if (open) for (let i = 0; i < open.length; i++) take(open[i].name.replace(/\.[^.]+$/, ""));
  else for (let i = 0; i < E.files.length; i++) if (!E.files[i].gone) take(String(E.files[i].label || ""));
  return Math.ceil(best + 110);
}

// index of the file opened first: the first one that is not a blank (the list order stays), the first of all when every file is a blank
const isBlankFile = (/** @type {any} */ s) => s.type === "blank" || /(^|[^a-z0-9])(blk|blank|bianco)([^a-z0-9]|$)/i.test(String(s.file));
function firstOpenK(/** @type {any[]} */ session) {
  const i = session.findIndex(s => !isBlankFile(s));
  return i < 0 ? 0 : i;
}
// a DDA file is named after the file only: its engine label ends with «· Full Scan»
const noExt = (/** @type {string} */ s) => String(s).replace(new RegExp(`\\.(${RUN_EXT})(\\.gz)?(?= · |$)`, "i"), "");
// labels without extension and unique: the later twins get « (2)»…
const uniqueLabels = (/** @type {{ label: string }[]} */ fs) => { const n = /** @type {Record<string, number>} */ ({}); fs.forEach(f => { n[f.label] = (n[f.label] || 0) + 1; if (n[f.label] > 1) f.label += " (" + n[f.label] + ")"; }); };
const noFullScan = (/** @type {string} */ label, /** @type {any} */ dda) => dda ? String(label).replace(/ · Full Scan(?=[+−-]?$)/, "") : label;
// the name the engine adds to a part of a mixed file (« · Full Scan», « · DDA», « · MS2», « · Precursor ion»...) is left out of a list row: the group header already says the mode
const noPart = (/** @type {string} */ label) => String(label).replace(/ · (?:Full Scan|DDA|MRM|MS\d|Precursor ion|Neutral loss|Neutral gain|EMC|TDF|ER|Lock mass)(?=[+−-]?$)/, "");

// the live spectrum of a chromatogram shows the file the user picked in the list (unless the spectrum's own file menu was used)
function followSpectra(/** @type {any} */ f) {
  E.panels.forEach(q => { if (q.type === "spec" && q.link != null && q.dda == null && !q.all && !q.kSet && q.tab === f.kind && q.k !== f.k) { q.k = f.k; if (q.el && f.vis) { ctl(q); draw(q); } } });
}

// the work area follows the files shown and the panels open: panels, loading table or landing (area-lavoro.js, syncWork)
function syncWorkEmpty() { if (typeof syncWork === "function") syncWork(); }

// drag and drop (and long press on touch screens) to reorder the files of the list (called by renderFileList)
function bindFileReorder() {
  // Reorder files via HTML5 drag & drop and touch long-press
  let touchTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null), touchDragging = /** @type {number | null} */ (null), touchStartX = 0, touchStartY = 0;
  Q("#flst").querySelectorAll(".fl[data-k]:not(.pr)").forEach((/** @type {ElementoDati} */ el) => {
    const k = +el.dataset.k;

    bindDragDrop(el, k);

    el.onpointerdown = (/** @type {PointerEvent} */ e) => {
      if (/** @type {HTMLElement} */ (e.target).closest("input") || /** @type {HTMLElement} */ (e.target).closest(".pr-tog") || e.button !== 0) return;
      touchStartX = e.clientX; touchStartY = e.clientY; loadScript("groups-dnd.js");
      touchTimer = setTimeout(() => {
        touchDragging = k; loadScript("groups-dnd.js").then(() => GDND.start(k, true));
        el.classList.add("fl-dragging");
        try { el.setPointerCapture(e.pointerId); } catch (_) { /* the pointer is already gone: dragging still works without capture */ }
      }, 350);
    };

    // the native drag of a mouse takes over: WebKit sends no pointercancel then, so the long press would start a second drag after the drop and the list would stay on hold
    el.addEventListener("dragstart", () => { if (touchTimer) { clearTimeout(touchTimer); touchTimer = null; } });

    el.onpointermove = (/** @type {PointerEvent} */ e) => {
      if (!touchDragging && touchTimer && Math.hypot(e.clientX - touchStartX, e.clientY - touchStartY) > 8) { clearTimeout(touchTimer); touchTimer = null; }
      if (touchDragging != null) {
        if (window.GDND && GDND.move(e.clientY)) { document.querySelectorAll("#flst .fl").forEach(f => f.classList.remove("drop-before", "drop-after")); return; }
        const target = /** @type {HTMLElement | null | undefined} */ (document.elementFromPoint(e.clientX, e.clientY)?.closest(".fl[data-k]:not(.pr)"));
        document.querySelectorAll("#flst .fl").forEach(f => { if (f !== target) f.classList.remove("drop-before", "drop-after"); });
        if (target && target !== el) {
          const rect = target.getBoundingClientRect(), before = e.clientY < rect.top + rect.height / 2;
          target.classList.toggle("drop-before", before); target.classList.toggle("drop-after", !before);
        }
      }
    };
    const endTouch = (/** @type {PointerEvent} */ e) => {
      if (touchTimer) { clearTimeout(touchTimer); touchTimer = null; }
      if (touchDragging != null) {
        const fromK = touchDragging; touchDragging = null;
        try { el.releasePointerCapture(e.pointerId); } catch (_) { /* capture already released with the pointer */ }
        if (e.type === "pointerup" && window.GDND && GDND.end(e.clientY)) { document.querySelectorAll("#flst .fl").forEach(f => f.classList.remove("fl-dragging", "drop-before", "drop-after")); return; }
        const target = /** @type {HTMLElement | null | undefined} */ (document.elementFromPoint(e.clientX, e.clientY)?.closest(".fl[data-k]:not(.pr)"));
        const isBefore = target?.classList.contains("drop-before");
        document.querySelectorAll("#flst .fl").forEach(f => f.classList.remove("fl-dragging", "drop-before", "drop-after"));
        if (target && +(/** @type {string} */ (target.dataset.k)) !== fromK) reorderFiles(fromK, +(/** @type {string} */ (target.dataset.k)), isBefore);
      }
    };
    el.onpointerup = endTouch;
    el.onpointercancel = (/** @type {PointerEvent} */ e) => { if (touchDragging != null && window.GDND) GDND.cancel(); endTouch(e); };
  });
}

// the parts of the read report that were not read whole, one per line (the engine's own short text): "" without a report
function partsText(/** @type {string} */ file) {
  try {
    const r = JSON.parse(window.LETTORI_MOD.report.get(file) || "null");
    return r ? (r.parts || []).filter((/** @type {any} */ p) => p.state !== "read").map((/** @type {any} */ p) => "\n· " + p.detail).join("") : "";
  } catch (_) { return ""; }
}

// what a file read in part lacks, in the words of its row of the loading: "" for a whole one (also said in the study report, rapporto-corpo.js)
function partText(/** @type {string} */ file) {
  const lr = /** @type {any} */ (window).MZLAB_LR, n = lr?.missing?.get(file) || 0;
  if (!n && !lr?.broken?.(file)) return "";
  const row = lr.files.get(file) || {}, note = lr.noteKey(file), cause = lr.causes.get(file) || "", read = (row.n_spectra || row.scans || 0) - (note === "conv.row.noEvent" ? 0 : lr.short?.get(file) || 0), fix = (/** @type {number} */ x) => I18N.fix(x, 0);
  const p = { read: fix(read), declared: fix(read + n), n: fix(n) };
  // a cause without a row text of its own says what its warning says: only a cut file "ends before the rest"
  return note ? I18N.t(note, p) : cause && cause !== "warn.file.truncated" ? I18N.t("conv.row.part", p) + "\n" + I18N.t(cause) : I18N.t("conv.row.missing", p) + "\n" + I18N.t("warn.file.truncated");
}

// a file the engine indexed itself (an mzML, a .raw) with something missing or damaged: the same words as its row of the loading. No link: a cut copy is to be copied again, not donated
function lossChip(/** @type {string} */ file) {
  const text = partText(file);
  if (!text) return "";
  const lr = /** @type {any} */ (window).MZLAB_LR, n = lr.missing.get(file) || 0, row = lr.files.get(file) || {}, note = lr.noteKey(file), read = (row.n_spectra || row.scans || 0) - (note === "conv.row.noEvent" ? 0 : lr.short?.get(file) || 0);
  const txt = note === "conv.row.checksum" || note === "conv.row.storedCopy" ? I18N.t("files.row.damaged") : note === "conv.row.textCopy" ? I18N.t("files.row.repaired") : note || !read ? I18N.t("files.row.partial") : I18N.t("conv.row.readpct", { percent: I18N.fix(Math.round(read * 1000 / (read + n)) / 10, 1) });
  const tip = EH(text);
  return `<abbr class="ftag" tabindex="0" data-partial="${n}" title="${tip}" aria-label="${txt}. ${tip}">${txt}</abbr>`;
}

// a file the reader understood only in part: a short chip, the count in the tooltip (the conversion table says the rest, with «Donate this file»)
function partialChip(/** @type {FileAperto} */ f) {
  const file = f.file.split("#")[0];      // the items of a mixed run (full scan and MS2) are parts of one file
  const n = window.LETTORI_MOD && window.LETTORI_MOD.missing.get(file);
  if (!n || window.LETTORI_MOD.causes.get(file)) return lossChip(file);      // a damaged archive is to be copied again, not donated
  const got = window.LETTORI_MOD.read.get(file) || 0, pct = got ? Math.round(got * 1000 / (got + n)) / 10 : 0;   // the percent needs the scans read: without them the chip only says "in part"
  const note = /** @type {any} */ (window).MZLAB_LR?.noteKey(file) || "";
  const txt = got && !note ? I18N.t("conv.row.readpct", { percent: I18N.fix(pct, 1) }) : I18N.t("files.row.partial"), tip = EH(I18N.t(note || "files.row.partial.tip", { n: I18N.fix(n, 0), read: I18N.fix(got, 0), declared: I18N.fix(got + n, 0) }) + partsText(file));
  // the chip is the «Donate this file» link: the public form, filled with the format only (diagnosi.js offerta)
  const url = typeof DIAG !== "undefined" && DIAG.offerta({ codice: "", causa: "partial", dettagli: { format: (/\.([A-Za-z0-9]{1,6})$/.exec(file) || ["", "?"])[1].toLowerCase() } }, window.MZLAB_VERSION, "partial");
  return url ? `<a class="ftag lnk" data-partial="${n}" href="${EH(url)}" target="_blank" rel="noopener" title="${tip}">${txt}</a>` : `<abbr class="ftag" tabindex="0" data-partial="${n}" title="${tip}">${txt}</abbr>`;
}

/** the polarity sign of a row, drawn on the grid of the remove cross: the height of a + in the text changes with the system font */
const POL_PATH = /** @type {Record<string, string>} */ ({ positive: "M6 2v8M2 6h8", negative: "M2 6h8", mixed: "M6 1.5v6M3 4.5h6M3 10h6" });
/** @param {(file: FileAperto, hasPr: boolean, prOpen: boolean, sign: string) => string} fileInfo */
function fileRowRenderer(fileInfo) {
  const row = (/** @type {FileAperto} */ f) => {
    const hasPr = lrTog() && f.kind === ESP.ms2 && f.precursors && f.precursors.length;
    const prOpen = f._prOpen !== false;
    const prList = hasPr ? [...new Set(f.precursors)].sort((a, b) => a - b) : [];
    // File metadata reports polarity, not an ion source. Keep the loading table and legend independent.
    const pol = f.polarity === "positive" ? I18N.t("files.ions.positive") : f.polarity === "negative" ? I18N.t("files.ions.negative") : f.polarity === "mixed" ? I18N.t("files.ions.mixed") : "";
    const sign = pol ? `<span class="pol" role="img" aria-label="${EH(pol)}" data-tip="${EH(pol)}">${POLS[f.polarity][0]}<svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="${POL_PATH[f.polarity]}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg></span>` : "";
    const file = fileBase(f.file), name = f.label && f.label !== noExt(file) && f.label !== file ? f.label + " · " + file : file;
    const show = I18N.t("files.showHide") + " " + name;
    return `<div class="fl ${f.k === E.cur ? "cur" : ""}"${f.k === E.cur ? ' aria-current="true"' : ""} data-tip="${EH(name)}" data-k="${f.k}" draggable="true" style="flex-wrap:wrap">
      <input type="checkbox" data-k="${f.k}" ${f.vis ? "checked" : ""} style="--fc:${EH(f.color)};--fc-on:${fcOn(f.color || "")}" aria-label="${EH(show)}" data-tip="${EH(pol ? show + " · " + pol : show)}"${pol ? ` aria-description="${EH(pol)}"` : ""}>
      ${fileInfo(f, !!hasPr, prOpen, sign)}
      <button type="button" class="fl-x" data-rm="${f.k}" aria-label="${EH(I18N.t("files.row.remove", { name }))}" title="${EH(I18N.t("files.row.remove", { name }))}"><svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg></button>
      ${hasPr ? `<div class="pr-container" style="padding-left:22px;width:100%;box-sizing:border-box;margin-top:2px;${prOpen ? "" : "display:none;"}">` +
        prList.map(pr => `<div class="fl pr" style="padding-left:0;min-height:0;margin-bottom:2px;border-bottom:none"><input type="checkbox" data-pr="${pr}" data-pk="${f.k}" id="pr-${f.k}-${EH(pr)}" ${ms2RowOn(pr, f.k) ? "checked" : ""} style="--fc:${EH(precShade(f, pr))};--fc-on:${fcOn(precShade(f, pr))}" title="${I18N.t("files.addPair.title")}" aria-label="${EH(f.label)} · ${EH(I18N.t("files.prec.row", { mz: String(pr) }))}"><div class="fi"><b class="pn" data-pg="${pr}" data-pk="${f.k}" title="${I18N.t("files.precGo.title")}">${pr}</b></div></div>`).join("") +
        '</div>' : ""}
    </div>`;
  };
  return row;
}
