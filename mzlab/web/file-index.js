// @ts-strict
// The place of a file in E.files is also its index in the engine session and part of the trace keys ("m|2|tx"). When the places change (a file removed, the list
// put in another order, a list reopened file by file, a saved work opened again) everything that names a file by its place follows it here: the integrations with
// their history, the hidden traces, the panels, the undo stack and the engine. Classic script, loaded before explore.js.
/** @typedef {(k: number) => number} At  old place -> new place, -1 = the file is not here */
/** The trace keys and the records {k, key} of a place. */
const FILEKEY = (() => {
  const KEY = /^([a-z]\|)(\d+)(?=\|)/;
  const place = (/** @type {any} */ it) => { const m = KEY.exec(it?.key ?? ""); return m ? +m[2] : it?.k; };
  const rekey = (/** @type {string} */ key, /** @type {At} */ at) => key.replace(KEY, (_, a, k) => a + at(+k));
  /** A copy of a JSON value whose records {k, key} name the new places (the history of an integration holds older versions of itself). @param {any} v @param {At} at @returns {any} */
  const moved = (v, at) => {
    if (Array.isArray(v)) return v.map(x => moved(x, at));
    if (!v || Object.prototype.toString.call(v) !== "[object Object]") return v;
    // a name can be a trace key too: the names given to the peaks of the other files (`fn`)
    const o = Object.fromEntries(Object.entries(v).map(([n, x]) => [KEY.test(n) ? rekey(n, at) : n, moved(x, at)]).filter(([n]) => !/^[a-z]\|-1\|/.test(n)));
    if (typeof o.key === "string" && KEY.test(o.key)) { o.key = rekey(o.key, at); if (Number.isInteger(o.k)) o.k = at(o.k); }
    return o;
  };
  /** @param {any} it @param {At} at */
  const movedInt = (it, at) => { const o = moved(it, at); if (Number.isInteger(it.k)) o.k = at(it.k); return o; };
  return { KEY, place, rekey, movedInt };
})();

/** The memory of an open file: `id`, a number that no other file and no later place of this one has, and what a module keeps about the file (the matrix of uv-spettro.js). What is kept outside
 * CACHE is keyed by `id(f)`, never by the place or the name: an answer that arrives after a move or a removal stays under the old number, where nobody looks. */
const FILEMEM = (() => {
  /** @type {WeakMap<object, any>} */
  let bags = new WeakMap(), last = 0;
  const own = (/** @type {any} */ f) => { if (!f) return { id: 0 }; let b = bags.get(f); if (!b) bags.set(f, b = { id: ++last }); return b; };
  const id = (/** @type {any} */ f) => /** @type {number} */ (own(f).id);
  /** A Map for keys that hold only while the places stay (a name, a place): it starts empty after each change. @param {object} tag @returns {Map<string, any>} */
  const map = tag => own(tag).m ||= new Map();
  /** `now` is the new entry of the file of `was` (the list grew): it keeps its memory. @param {any} was @param {any} now */
  const same = (was, now) => { bags.set(now, own(was)); return now; };
  /** The places changed: every answer of the engine is asked again. CACHE, CHROM1 and RT_LAST are keyed by place; CANALI and XICLENS hold per-file answers too. */
  function forget() { bags = new WeakMap(); CACHE.clear(); CHROM1.clear(); if (typeof RT_LAST !== "undefined") RT_LAST.clear(); if (typeof SC !== "undefined") { SC.m.clear(); SC.n.clear(); } if (typeof CANALI !== "undefined") CANALI.clear?.(); if (typeof XICLENS !== "undefined") XICLENS.clear?.(); }
  return { own, id, map, same, forget };
})();

const FILEIDX = (() => {
  const { KEY, place, rekey, movedInt } = FILEKEY;
  /** The integrations and hidden traces of a panel record at their new places; what belongs to a file that is not here goes to `lost` with its name.
   * @param {any} p {ints, hid} @param {At} at @param {(k: number) => string | undefined} name @param {(it: any) => boolean} [bound] true = already at its new place @param {boolean} [live] true = the records are changed in place (an open edit points at its record) */
  function split(p, at, name, bound = () => false, live = false) {
    const lost = /** @type {any[]} */ ([]), ints = /** @type {any[]} */ ([]), hid = /** @type {Record<string, any>} */ ({});
    for (const it of p.ints || []) {
      const k = place(it), to = Number.isInteger(k) ? at(k) : k;
      if (bound(it) || to === k && !it.fn) ints.push(it); else if (to >= 0) ints.push(Object.assign(live ? it : {}, movedInt(it, at))); else lost.push({ file: name(k), k, int: it });
    }
    for (const [key, on] of Object.entries(p.hid || {})) {
      const m = KEY.exec(key), to = m ? at(+m[2]) : 0;
      if (to >= 0) hid[m ? rekey(key, at) : key] = on; else if (m) lost.push({ file: name(+m[2]), k: +m[2], hid: key, on });
    }
    return { ints, hid, lost };
  }
  /** The trace a panel integrates on: the clicked one again ("") when its file is not here. @param {string} key @param {At} at */
  const target = (key, at) => { const to = rekey(key, at); return /^[a-z]\|-1\|/.test(to) ? "" : to; };
  /** What waited on the panel for a file that is here again. @param {any} p @param {{ file: string }[]} files */
  function back(p, files) {
    if (!p.away?.length) return;
    p.away = p.away.filter((/** @type {any} */ a) => {
      const i = files.findIndex(f => f.file === a.file); if (i < 0) return true;
      if (a.int) p.ints.push(movedInt(a.int, () => i)); else (p.hid ||= {})[rekey(a.hid, () => i)] = a.on;
      return false;
    });
  }
  /** The JSON snapshot of an undo step. @param {any} e @param {any} st @param {At} at */
  function step(e, st, at) {
    if (typeof st !== "string" || !/^[[{]/.test(st)) return st;
    const name = () => undefined, ints = (/** @type {any[]} */ l) => split({ ints: l }, at, name).ints, v = JSON.parse(st);
    if (e.kind === "int") return JSON.stringify(Array.isArray(v) ? ints(v) : { ...v, i: ints(v.i) });
    if (e.kind === "cmd" && e.cmd === "xic.traces") return JSON.stringify([v[0], v[1], ints(v[2] || [])]);
    if (e.kind === "cmd" && e.cmd === "series.visibility") return JSON.stringify([split({ hid: v[0] }, at, name).hid, v[1]]);
    if (e.kind === "cmd" && e.cmd === "spec.display") return JSON.stringify(v.map((/** @type {any[]} */ [f, o]) => f === "ticbg" && o?.blank ? [f, { ...o, blank: at(+o.blank) < 0 ? "" : String(at(+o.blank)) }] : [f, o]));
    if (e.kind !== "fields") return st;
    for (const f of ["bk", "bg", "ref"]) if (v[f] != null && v[f] !== "" && !isNaN(+v[f])) { const i = at(+v[f]); v[f] = i < 0 ? "" : typeof v[f] === "string" ? String(i) : i; }
    return JSON.stringify(v);
  }
  /** After E.files took new places: every open panel, the current file, the reference and the undo steps follow their file by name.
   * @param {string[]} oldNames the names at the old places @param {{ file: string }[]} files the new list @param {boolean} [wait] true = a file not in the list can come back: its integrations wait on the panel; false = it was removed */
  function follow(oldNames, files, wait = false) {
    const by = new Map(files.map((f, i) => [f.file, i])), at = (/** @type {number} */ k) => by.get(oldNames[k]) ?? -1;
    const remap = (/** @type {any} */ o, /** @type {string} */ key, /** @type {any} */ none) => remapFileIndex(o, key, none, oldNames, files);
    for (const p of E.panels) {
      const r = split(p, at, k => oldNames[k], undefined, true), cmp = p._cmp;
      p.ints = r.ints;
      if (KEY.test(p.intf || "")) p.intf = target(p.intf, at);
      if (cmp?.hist) cmp.hist = cmp.ref?.peakHistory ?? cmp.hist;
      if (p.hid) p.hid = r.hid;
      if (wait && r.lost.length) p.away = (p.away || []).concat(r.lost);
      back(p, files);
      if (p._sk != null) p._sk = by.has(oldNames[p._sk]) ? at(p._sk) : null;
      if (p.ks) p.ks = p.ks.map(at).filter((/** @type {number} */ k) => k >= 0);
      if (!wait && p.intExclusions) p.intExclusions = savedExclusions(p.intExclusions);
      for (const t of p.traces || []) if (t.k != null && at(t.k) >= 0) t.k = at(t.k);
      remap(p, "k", 0); remap(p, "ref", ""); remap(p, "bk", ""); if (p.bg !== "w" && p.bg !== "x") remap(p, "bg", ""); if (p.ticbg) remap(p.ticbg, "blank", "");
    }
    remap(E, "cur", 0);
    if (!wait && S.ref.k !== "auto" && at(+S.ref.k) < 0) S.ref.k = "auto"; else remap(S.ref, "k", "auto");      // never the file that took its place
    for (const t in E.curBy || {}) if (at(E.curBy[t]) >= 0) E.curBy[t] = at(E.curBy[t]);
    const st = typeof HISTORY === "undefined" ? null : HISTORY?.stack; if (!st) return;
    for (const e of st.v.concat(st.r)) { e.before = step(e, e.before, at); e.after = step(e, e.after, at); }
    st.bytes = st.v.reduce((n, e) => n + st.weight(e), 0);
  }
  /** The part of a saved panel that names files by place, for the files open now. @param {any} sp @param {string[]} names the files at the places of the record @param {Set<string>} [gone] only for the notebook, whose batch windows are already placed (integra-batch-restore.js): the files removed on purpose */
  function load(sp, names, gone) {
    const at = (/** @type {number} */ k) => names[k] === undefined ? k : E.files.findIndex((/** @type {any} */ f) => f.file === names[k]);
    const r = split(sp, at, k => names[k], gone ? batchTarget : undefined);
    const p = { ints: r.ints, hid: r.hid, intf: KEY.test(sp.intf || "") ? target(sp.intf, at) : sp.intf, away: (sp.away || []).concat(r.lost.filter(a => !gone?.has(a.file))) };
    back(p, E.files); return p;
  }
  /** Older versions read the Shimadzu `.lcd` channels with the same masses as one trace, their sum: the integrations of a work saved without `mrmIds` are marked, and mrm-rebind.js does not trust their number when the file is such a `.lcd` and two channels fit. @param {any} ui NB.ui */
  function markOld(ui) {
    if (ui.mrmIds) return;
    ui.mrmIds = 1;
    for (const p of ui.panels) for (const it of p?.ints || []) if (/^m\|/.test(it?.key || "")) it.old = 1;
  }
  return { follow, load, markOld };
})();

/** What an older version did not save of a trace: an ion trace takes back the window its title names, a mass-defect one is marked (#10643). @param {any} t */
function savedWindow(t) {
  const m = t.ion && t.ppm == null && t.wda == null && !t.wins && /\u00b1 ([\d.]+) (ppm|Da)$/.exec(t.label);
  if (m) t[m[2] === "Da" ? "wda" : "ppm"] = +m[1];
  // a mass-defect trace saved without its filter: the title lacks the m/z range, so nothing is drawn and it says so
  const md = !t.ion && !t.mdf && t.w == null && /^MDF (\d\.\d+-\d\.\d+)/.exec(t.label);
  if (md) window.toast(t.label = I18N.t("pal.mdf.lost", { md: md[1] })), t.lost = true;
  return t;
}

/** The saved work names its files by name. Before it opens, each name becomes the one its content has now (matchSavedSamples: SHA-256 first), and a name taken by another content becomes
 * "name?hash", which no file can have (lr.js safeName): that part waits as for a missing file (session-away.js), and finds its file by content when it is opened. */
const SAVEDNAMES = (() => {
  const TEXT = new Set(["to", "label", "title", "note", "text", "anns"]), base = (/** @type {string} */ n) => n.split("#")[0];
  /** @param {any[]} files the open ones @param {any[]} session the entries with their SHA-256 @returns {Map<string, string>} saved name -> name now, only the ones that differ */
  function moves(files, session) {
    const { pairs, refused } = matchSavedSamples(files, session), to = new Map();
    const put = (/** @type {string} */ from, /** @type {string} */ now) => { to.set(from, now); to.set(base(from), base(now)); };
    for (const e of refused) if (e.sha256 && !e.file.includes("?")) { const [n, part] = e.file.split("#"); put(e.file, `${n}?${e.sha256.slice(0, 16)}${part ? "#" + part : ""}`); }
    for (const [f, e] of pairs) {
      put(e.file, f.file);
      if (e.oldId && f.sha256 && e.sha256 !== f.sha256) { to.set(e.sha256, f.sha256); delete e.oldId; }      // its integrations name the content too
    }
    for (const [a, b] of to) if (a === b) to.delete(a);
    return to;
  }
  /** Every name in a JSON value, in place: the values, and the keys (`a|b` names two files). @param {any} v @param {Map<string, string>} to @param {WeakSet<object>} seen @returns {any} */
  function rename(v, to, seen) {
    if (typeof v === "string") return to.get(v) ?? v;
    if (!v || typeof v !== "object" || seen.has(v)) return v;
    seen.add(v);
    if (Array.isArray(v)) { v.forEach((x, i) => { v[i] = rename(x, to, seen); }); return v; }
    const all = Object.entries(v); for (const [k] of all) delete v[k];
    for (const [k, x] of all) v[k.split("|").map(n => to.get(n) ?? n).join("|")] = TEXT.has(k) ? x : rename(x, to, seen);
    return v;
  }
  /** @param {any[]} files the open ones, or the new ones when others open @param {any[]} session @param {any[]} parts what holds the names */
  function follow(files, session, parts) {
    const to = moves(files, session); if (!to.size) return;
    // Waiting records belong to both the combined session and ui.away.session. Apply the name map once.
    const seen = new WeakSet();
    for (const p of [session, ...parts, NB.sampleEx, NB.mappaPunti]) rename(p, to, seen);
  }
  /** The notebook just read. One without `ui` has only roles, which SAMPLES.restore places and names. A work of 1.2 has no `fileIds`: its entries are marked `oldId` until their file has
   * the hash of now (matchSavedSamples), also through the saves of this version. @param {any[]} files */
  function load(files) {
    const u = NB.ui, session = [...(NB.session || []), ...(u?.away?.session || [])];
    if (!u?.fileIds) { for (const e of session) if (e?.sha256) e.oldId = 1; if (u) u.fileIds = 1; }
    if (!u || !session.length) return;
    const live = new Set(session.map(e => e.file)); follow(files, session, [u]);
    // the record of a removed file does not take the name a file has now
    if (u.files) { const now = new Set(session.map(e => e.file)); u.files = u.files.map((/** @type {any} */ f) => f.gone && now.has(f.file) && !live.has(f.file) ? { ...f, file: f.file + "?gone" } : f); }
  }
  return { load, follow, shown: (/** @type {string} */ n) => n.includes("?") ? I18N.t("session.away.other", { file: n.replace(/\?[^#]*/, "") }) : n };
})();

/** Moves the file at `fromK` before / after the one at `toK`: the engine session takes the same order. */
function reorderFilesRaw(/** @type {number} */ fromK, /** @type {number} */ toK, /** @type {boolean | undefined} */ isBefore) {
  if (fromK == null || toK == null || fromK === toK) return;
  const oldNames = E.files.map((/** @type {FileAperto} */ f) => f.file), src = E.files.find((/** @type {FileAperto} */ f) => f.k === fromK);
  if (!src || !E.files.some((/** @type {FileAperto} */ f) => f.k === toK)) return;
  E.files.splice(E.files.indexOf(src), 1);
  E.files.splice(E.files.findIndex((/** @type {FileAperto} */ f) => f.k === toK) + (isBefore ? 0 : 1), 0, src);
  E.files.forEach((/** @type {FileAperto} */ f, /** @type {number} */ k) => { f.k = k; });
  const names = E.files.map((/** @type {FileAperto} */ f) => f.file);
  /** @type {any} */ (window).MZLAB_LR?.reorder(names); E.key = JSON.stringify(names); S.sess = names.map(n => S.sess?.find((/** @type {any} */ s) => s.file === n) || { file: n });
  FILEMEM.forget(); FILEIDX.follow(oldNames, E.files); STATO.file(E.cur, "order");
  renderFileList(); redrawAll(); uiSave();
}
const reorderFiles = (/** @type {number} */ fromK, /** @type {number} */ toK, /** @type {boolean | undefined} */ isBefore) => fileViewDo(() => reorderFilesRaw(fromK, toK, isBefore));
