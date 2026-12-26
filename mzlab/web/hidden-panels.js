// @ts-strict
// Panels closed because their files were hidden in the file list: they wait here with their integrations, zoom and settings, and open again
// when the files are shown. The removal of the last shown file closes panels too: they wait for the hidden files that stay in the list.
// They are saved with the session (NB.ui.hidden). Classic script, loaded after lista-file.js.
/** @typedef {{ id: number, rec: Record<string, any>, saved: Record<string, any>, off?: any[], drew?: string[], places: any[][] }} HiddenPanel  rec: the record to open; saved: the one for the notebook; off: integrations of a batch that is not here; drew: the files that had the transitions or ions chosen in it */
/** A waiting spectrum or map opens on another file; the MS2 panel of a DDA file waits for a new scan. @param {Pick<HiddenPanel, "rec" | "saved">} h @param {string} file */
function hiddenMove({ rec, saved }, file) {
  for (const r of [rec, saved]) Object.assign(r, { k: file }, rec.dda == null ? {} : { sid: undefined, ion: undefined, avg: undefined, title: "MS2" });
}
/** A file this panel can open on is still in the list. A spectrum or a map of a removed file moves to that one, as it does when it is shown (cleanupOrphanPanels). @param {HiddenPanel} h */
function hiddenWaits({ rec, saved, drew }) {
  const files = E.files.filter((/** @type {any} */ f) => !f.gone), to = files.find((/** @type {any} */ f) => f.kind === rec.tab && (drew || rec.names).includes(f.file));
  if (!to) return false;
  if ((rec.type === "spec" || rec.type === "map") && !files.some((/** @type {any} */ f) => f.file === rec.k)) {
    hiddenMove({ rec, saved }, to.file);
  }
  return true;
}
/** The panel a waiting spectrum follows to another file: its chromatogram, or the Full Scan spectrum of an MS2 panel. @param {HiddenPanel} h @returns {number | null | undefined} */
const hiddenOwner = h => { const rel = h.rec.type === "spec" && h.places.find(r => r[0] === h.id)?.[4]; return rel ? rel[PANEL_REL.indexOf("link")] ?? rel[PANEL_REL.indexOf("dda")] : null; };
/** Takes the files removed for good out of a waiting panel, so a later file with the same name does not get their integrations; false = nothing is left to wait for. @param {HiddenPanel} h @param {Set<string>} out */
function hiddenWithout(h, out) {
  const { rec, saved, drew } = h, names = rec.names, stays = (/** @type {any} */ x) => !out.has(names[FILEKEY.place(x)]);
  for (const r of [rec, saved]) {
    if (r.ints) r.ints = r.ints.filter(stays);
    if (r.hid) r.hid = Object.fromEntries(Object.entries(r.hid).filter(([key]) => stays({ key })));
    if (r.away) r.away = r.away.filter((/** @type {any} */ a) => !out.has(a.file));
  }
  return (hiddenOwner(h) != null || !out.has(rec.k)) && (drew || names).some((/** @type {string} */ n) => !out.has(n));
}
/** The spectra of a chromatogram that opens come with it: their own file is not shown, so they move to one that is, as they do on the page (cleanupOrphanPanels).
 *  @param {HiddenPanel[]} open gets them too @param {HiddenPanel[]} list every waiting panel @returns {Set<number>} the MS2 panels that go on waiting: the shown file has no MS2 */
function hiddenFollow(open, list) {
  const come = new Map(open.map(h => [h.id, h])), apart = /** @type {Set<number>} */ (new Set());
  for (const h of open) for (const s of list) {      // `open` grows: an MS2 panel follows the Full Scan spectrum that has just come
    if (come.has(s.id) || hiddenOwner(s) !== h.id) continue;
    const { tab, names, prec, dda } = s.rec, own = E.files.find((/** @type {any} */ f) => f.file === h.rec.k);
    const to = dda != null ? own && window.DDA?.ms2Item(own)
      : E.files.find((/** @type {any} */ f) => f.kind === tab && f.vis && !f.gone && (tab !== ESP.ms2 || names.includes(f.file) && (prec == null || ms2Holds(f, prec))));
    if (!to || to.gone) { apart.add(s.id); continue; }
    hiddenMove(s, to.file); come.set(s.id, s); open.push(s);
  }
  return apart;
}
/** An MS2 panel that waited alone is again the one of its Full Scan spectrum. @param {any} p */
function hiddenPair(p) {
  const survey = p.dda == null || p.extra ? null : E.panels.find((/** @type {any} */ q) => q.id === p.dda);
  if (survey) survey.duo ??= p.id;
}
const HIDDEN = (() => {
  /** @type {HiddenPanel[]} */ let list = [];
  let seq = -1;      // ids of the panels read from the notebook: never one of a panel of the page
  const now = (/** @type {number} */ id) => HISTORY ? HISTORY.idNow(id) : id;
  const live = (/** @type {number | null} */ id) => id == null ? undefined : E.panels.find((/** @type {any} */ p) => p.id === now(id));
  const relOf = (/** @type {HiddenPanel} */ h) => /** @type {(number | null)[]} */ (h.places.find(r => r[0] === h.id)?.[4] || []);
  const shown = (/** @type {string} */ name) => E.files.some((/** @type {any} */ f) => f.file === name && f.vis && !f.gone);
  /** The files where an MRM or SIM panel drew the channels chosen in it: a sample without them opens on its own default, not on this panel. @type {WeakMap<object, Set<string>>} */
  const seen = new WeakMap();
  /** @param {any} p @returns {string[] | undefined} */
  const drewOf = p => {
    const want = [p.tr || []].flat(); if (!ESP.mrm(p) || !want.length || want[0] === "__all") return undefined;
    const s = seen.get(p) || new Set(); seen.set(p, s);
    for (const x of p._a?.sr || []) if (want.includes(x.ion) && E.files[x.k]) s.add(E.files[x.k].file);
    return s.size ? [...s] : undefined;
  };
  /** Its files are on the page again: the one it draws, or for a chromatogram any file of its type, also one added meanwhile: on the page it draws them all, and a second one would open for the new file. */
  const ready = (/** @type {HiddenPanel} */ h, /** @type {string[]} */ keys = []) => {
    const { type, tab, k, names, prec } = h.rec, ms2 = tab === ESP.ms2, channels = h.drew && [h.rec.tr].flat().some((/** @type {string} */ t) => keys.includes(t));
    // the MS2 pairs follow the shown file by themselves: theirs come back only to an empty tab, over a file that holds the precursor
    if (ms2 && E.panels.some((/** @type {any} */ p) => p.tab === tab)) return false;
    // none of its files is in the list: they are set aside with the other resolution, and the files here get their own layout (a DDA run has its MS2 panel)
    if (!names.some((/** @type {string} */ n) => E.files.some((/** @type {any} */ f) => f.file === n && !f.gone))) return false;
    const any = E.files.some((/** @type {any} */ f) => f.kind === tab && (channels || (h.drew || (ms2 ? names : [f.file])).includes(f.file)) && shown(f.file) && (!ms2 || prec == null || ms2Holds(f, prec)));
    return type === "spec" || type === "map" ? any && shown(k) : any;
  };
  /** Panels an undo opened meanwhile do not wait any more. */
  const prune = () => { list = list.filter(h => !live(h.id)); };
  /** The open panels as they are, for `wait`. @returns {HiddenPanel[]} */
  function snap() {
    prune(); const places = placesNow();      // before the closes: a panel an undo opened again must not wait twice
    return E.panels.filter((/** @type {any} */ p) => !p._pre).map((/** @type {any} */ p) =>
      ({ id: p.id, rec: JSON.parse(JSON.stringify(panelRec(p))), saved: JSON.parse(JSON.stringify(panelRec(p, true))), off: offlineBatch.get(p), drew: drewOf(p), places }));
  }
  /** The panels of `before` closed since then wait. @param {HiddenPanel[]} before */
  const wait = before => { list.push(...before.filter(h => !live(h.id) && hiddenWaits(h))); };
  /** Runs a change of the ticks; the panels it closes wait. @param {() => void} fn */
  function keep(fn) { const before = snap(); fn(); wait(before); }
  /** Files removed for good. @param {Set<string>} out */
  const freed = out => { list = list.filter(h => hiddenWithout(h, out)); };
  /** Opens again the waiting panels whose files are shown. @param {string[]} [keys] the channels of the MRM and SIM samples shown, once they are read: another sample with those of a panel opens it too */
  function back(keys) {
    prune();
    let open = list.filter(h => ready(h, keys)); const waits = new Set(list.map(h => h.id));
    const apart = hiddenFollow(open, list);
    // a panel tied to one that still waits comes back with it
    for (let n = -1; n !== open.length;) { n = open.length; const ids = new Set(open.map(h => h.id)); open = open.filter(h => relOf(h).every(id => id == null || !waits.has(id) || ids.has(id) || apart.has(id))); }
    if (!open.length) return;
    list = list.filter(h => !open.includes(h));
    const others = E.panels.slice(), last = open[open.length - 1].places;
    syncWork();      // the area shows first, so the panels take its real width
    const made = open.map(h => { const p = reopenAs(h.id, h.rec); if (h.off) offlineBatch.set(p, h.off); if (h.drew) seen.set(p, new Set(h.drew)); return p; });
    // the page as it was, if the panels left on it did not change; else under them
    const at = new Map(last.map(r => [now(r[0]), r[1]])), stay = others.slice().sort(LAYOUT.ordine);
    const same = open.every(h => h.places === last) && stay.every((/** @type {any} */ p, /** @type {number} */ i) => at.has(p.id) && (!i || at.get(stay[i - 1].id) <= at.get(p.id)));
    if (same) placesBack(last);
    else {
      const rows = open.map(h => h.places.find(r => r[0] === h.id) || [h.id, h.rec.y, h.rec.riga, h.rec.quota, []]);
      const off = others.reduce((/** @type {number} */ m, /** @type {any} */ p) => Math.max(m, p.y + p.h), 0) + 24 - minOf(rows.map(r => r[1])), top = others.reduce((/** @type {number} */ m, /** @type {any} */ p) => Math.max(m, (p.riga ?? 0) + 1), 0);
      placesBack(rows.map(([id, y, riga, quota, rel]) => [id, y + off, riga == null ? riga : riga + top, quota, rel]));
    }
    made.forEach(hiddenPair);
    cleanupOrphanPanels(); relayout(); fitHost();
    made.forEach(p => { if (E.panels.includes(p)) ctl(p); });
  }
  /** For the notebook: the ties are places in this list. */
  const save = () => {
    prune(); if (!list.length) return undefined;
    return list.map(h => ({ ...h.saved, names: h.rec.names, drew: h.drew, ...Object.fromEntries(PANEL_REL.map((k, i) => { const id = relOf(h)[i], at = id == null ? -1 : list.findIndex(x => x.id === id); return [k, at < 0 ? undefined : at]; })) }));
  };
  /** @param {any} saved NB.ui.hidden */
  function load(saved) {
    const all = Array.isArray(saved) ? saved : [], first = seq; seq -= all.length;
    const id = (/** @type {any} */ i) => Number.isInteger(i) && i >= 0 && i < all.length ? first - i : null;
    const places = all.map((sp, i) => [id(i), sp.y || 0, sp.riga, sp.quota, PANEL_REL.map(k => id(sp[k]))]);
    list = all.map((sp, i) => {
      const off = (sp.ints || []).filter(batchTarget), ints = (sp.ints || []).filter((/** @type {any} */ x) => !batchTarget(x));
      return { id: first - i, rec: { names: [], ...NBP.restoreSpectrum({ ...sp, ints }) }, saved: sp, off: off.length ? off : undefined, drew: Array.isArray(sp.drew) ? sp.drew : undefined, places };
    });
  }
  return { snap, wait, keep, freed, back, prune, save, load, all: () => list, clear: () => { list = []; } };
})();
// Keep one snapshot per removal, including a batch: after its first file leaves,
// a spectrum can temporarily move to a different file before it closes.
function filePanelUndo() {
  const before = E.panels.map(q => ({id:q.id, rec:panelRec(q)})), places = placesNow();
  const live = new Set(before.map(row => row.id));
  let pending = 0, filled = false;
  return {
    /** Files are still shown but every panel closed with the one that left: their starting layout opens, never an empty page. */
    refill() { if (!E.panels.length && tabFiles().some(g => g.vis)) { ensureLayout(); filled = true; } },
    removed() {
      pending++;
      const current = new Set(E.panels.map(q => q.id));
      for (const id of live) if (!current.has(id)) live.delete(id);
    },
    restore() {
      if (--pending || live.size === before.length) return;
      if (filled) E.panels.slice().forEach(q => closePanel(q));
      const open = (/** @type {number} */ id) => E.panels.some(q => q.id === (HISTORY ? HISTORY.idNow(id) : id));      // back with a hidden file shown meanwhile
      for (const {id, rec} of before) if (!live.has(id) && !open(id)) reopenAs(id, rec);
      placesBack(places);
      relayout(); fitHost();
    }
  };
}
