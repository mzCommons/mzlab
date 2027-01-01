// @ts-strict
// @ts-noany
"use strict";
// Lists of reference m/z (known contaminants: Keller 2008, laboratory contaminants, user suspect lists).
// ONE engine for every list of reference: unit resolution (nominal m/z ±0.5 Da, ordered by proximity) and high resolution (ppm tolerance).
// Pure functions first (also run by node in tests/test_liste.py); page UI (mount, dialogs, IndexedDB storage) below.
// Principle 1 of CLAUDE.md: in low resolution, coincidences are often accidental. The program NEVER shows automatic annotations on LR spectra.
const LISTE = (() => {
  // ---------------------------------------------------------------- pure part
  const tolDa = (/** @type {number} */ mz, /** @type {number} */ ppm) => Math.max(mz * ppm * 1e-6, mz < 200 ? 0.001 : 0);

  // index: the active lists, one array per polarity sorted by m/z (a list item with pol 0 goes in both)
  function buildIndex(/** @type {Bag[] | null | undefined} */ lists, /** @type {Bag | null | undefined} */ active) {
    const /** @type {Bag[]} */ pos = [], /** @type {Bag[]} */ neg = [];
    (lists || []).forEach((/** @type {Bag} */ L) => {
      if (!L) return;
      if (active && active[L.id] === false) return;
      (L.items || []).forEach((/** @type {Bag} */ it) => {
        const /** @type {Bag} */ x = { ...it, clsKey: it.cls, list: L.id, listName: L.name || L.id, listBuiltin: !!L.builtin };
        if (it.series && it.series.n != null && typeof I18N !== "undefined") { x.baseName = String(x.name).replace(/ n=\d+$/, ""); x.name = I18N.t(it.series.n === 1 ? "lst.unitName.one" : "lst.unitName.many", { name: x.baseName, n: it.series.n }); }    // a polymer series is named by its repeat units, not by the bare «n=3» of the data
        if (it.pol !== -1) pos.push(x);
        if (it.pol !== 1) neg.push(x);
      });
    });
    const by = (/** @type {Bag} */ a, /** @type {Bag} */ b) => a.mz - b.mz;
    pos.sort(by); neg.sort(by);
    return { pos, neg };
  }

  const lower = (/** @type {Bag[]} */ a, /** @type {number} */ v) => {
    let lo = 0, hi = a.length;
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if (a[m].mz < v) lo = m + 1;
      else hi = m;
    }
    return lo;
  };

  // polarity of a file/search: "positive" / 1, "negative" / -1, anything else = both
  const arrays = (/** @type {Bag} */ idx, /** @type {string | number | null | undefined} */ pol) => (pol === "positive" || pol === 1 ? [idx.pos] : pol === "negative" || pol === -1 ? [idx.neg] : [idx.pos, idx.neg]);

  // High-resolution search by ppm, or nominal search by Da if isNominal / da tolerance is passed
  function find(/** @type {Bag | null} */ idx, /** @type {string | number | null | undefined} */ pol, /** @type {number} */ mz, /** @type {number | Bag | null | undefined} */ tol, isNominal = false) {
    if (!idx) return [];
    const nominal = isNominal || (typeof tol === "object" && tol && tol.nominal);
    const t = nominal ? (typeof tol === "number" ? tol : (tol && tol.da) || 0.5) : tolDa(mz, typeof tol === "number" ? tol : (tol && tol.ppm) || 5);
    const /** @type {Bag[]} */ out = [], seen = new Set();
    arrays(idx, pol).forEach(a => {
      for (let i = lower(a, mz - t); i < a.length && a[i].mz <= mz + t; i++) {
        const k = a[i].list + ":" + a[i].id + ":" + a[i].adduct + ":" + a[i].mz;
        if (!seen.has(k)) {
          seen.add(k);
          const diff = mz - a[i].mz;
          out.push({ ...a[i], diffDa: diff, err: (diff / a[i].mz) * 1e6 });
        }
      }
    });
    return nominal ? out.sort((p, q) => Math.abs(p.diffDa) - Math.abs(q.diffDa)) : out.sort((p, q) => Math.abs(p.err) - Math.abs(q.err));
  }

  // true when an entry of the list `listId` lies within the ppm window of an m/z: the same window as find(), nothing allocated
  function hasMatch(/** @type {Bag | null} */ idx, /** @type {string | number | null | undefined} */ pol, /** @type {number} */ mz, /** @type {number} */ ppm, /** @type {string} */ listId) {
    const t = tolDa(mz, typeof ppm === "number" ? ppm : 5);
    for (const a of idx ? arrays(idx, pol) : []) for (let i = lower(a, mz - t); i < a.length && a[i].mz <= mz + t; i++) if (a[i].list === listId) return true;
    return false;
  }
  // The table of the panel asks Rust (reflist-match/1, `api/reflist_match`): the active ions go as three columns (m/z, polarity, one group per
  // distinct list:id:adduct:mz), the answer is positions in that list. Same entries and order as find(), which the synchronous hover and menu callers keep.
  const flatCache = new WeakMap();
  const flatOf = (/** @type {Bag} */ idx) => {
    let f = flatCache.get(idx);
    if (!f) {
      const items = [...new Set([...idx.pos, ...idx.neg])], groups = new Map();
      f = { items, cols: { mz: items.map(i => i.mz), pol: items.map(i => i.pol ?? 0), group: items.map(i => { const k = i.list + ":" + i.id + ":" + i.adduct + ":" + i.mz; return groups.get(k) ?? (groups.set(k, groups.size), groups.size - 1); }) } };
      flatCache.set(idx, f);
    }
    return f;
  };
  async function lookup(/** @type {Bag} */ idx, /** @type {number} */ mz, /** @type {boolean} */ byDa, /** @type {number} */ tol) {
    const f = flatOf(idx), r = await fetch("api/reflist_match", { method: "POST", body: JSON.stringify({ mz, unit: byDa ? "da" : "ppm", tol, items: f.cols }) });
    const j = await r.json();
    if (!r.ok) throw new Error(j.error || r.statusText);
    return j.hits.map((/** @type {Bag} */ h) => ({ ...f.items[h.i], diffDa: h.diff, err: h.err }));
  }
  /** What the filter field holds, as the reader says (read/1): an m/z, with its own tolerance when one is typed («305.12 5 ppm», else the choice of the Adducts & losses panel), or a text to look for. */
  async function filterOf(/** @type {string} */ q) {
    const text = q.trim(), o = CALCQUI.opts(await CALCQUI.read(q, 0)), as = { mz: NaN, txt: text.toLowerCase(), byDa: o.unit === "da", tol: o.tol };
    if (!text) return as;
    const a = await fetch("api/read", { method: "POST", body: JSON.stringify({ text, want: ["number", "mz"] }) }).then(r => r.json()).catch(() => ({}));
    const r = (a.readings || [])[0], mz = r ? r.mz ?? r.value : NaN;
    if (!(mz > 0)) return as;
    return r.tol ? { mz, txt: "", byDa: r.tol.unit !== "ppm", tol: r.tol.unit === "mda" ? r.tol.value / 1000 : r.tol.value } : { ...as, mz, txt: "" };
  }
  // Nominal search at unit resolution (default ±0.5 Da, ordered by proximity |Δ m/z|)
  function findNominal(/** @type {Bag} */ idx, /** @type {string | number | null | undefined} */ pol, /** @type {number} */ mz, tolDaVal = 0.5) {
    return find(idx, pol, mz, tolDaVal, true);
  }

  // series: three or more consecutive members (n, n+1, n+2...) of the same polymer and adduct among the peaks of the spectrum.
  function seriesRuns(/** @type {Bag} */ idx, /** @type {string | number | null | undefined} */ pol, /** @type {number[]} */ mzs, /** @type {number} */ ppm, minRun = 3) {
    const found = new Map(), arrs = arrays(idx, pol), /** @type {Bag[]} */ hit = [];
    // same entries and same order as find() would give for each peak (by |error|, ties in list order), without cloning or deduplicating what is not a series member
    for (const m of mzs) {
      const t = tolDa(m, typeof ppm === "number" ? ppm : 5);
      hit.length = 0; for (const a of arrs) for (let i = lower(a, m - t); i < a.length && a[i].mz <= m + t; i++) if (a[i].series && a[i].series.n != null) hit.push(a[i]);
      if (hit.length > 1) hit.sort((p, q) => Math.abs((m - p.mz) / p.mz * 1e6) - Math.abs((m - q.mz) / q.mz * 1e6));
      for (const it of hit) {
        const k = it.list + ":" + it.series.id;
        found.get(k)?.set(it.series.n, it) ?? found.set(k, new Map([[it.series.n, it]]));
      }
    }
    const out = new Map();
    found.forEach((byN, k) => {
      const ns = [...byN.keys()].sort((a, b) => a - b);
      let i = 0;
      while (i < ns.length) {
        let j = i;
        while (j + 1 < ns.length && ns[j + 1] === ns[j] + 1) j++;
        if (j - i + 1 >= minRun) {
          const nm = String(byN.get(ns[i]).baseName || byN.get(ns[i]).name).split(" (")[0];
          const txt = `serie ${nm} (n = ${ns[i]}-${ns[j]})`;
          for (let q = i; q <= j; q++) out.set(k + "#" + ns[q], txt);
        }
        i = j + 1;
      }
    });
    return out;
  }

  // the panel shows list names without a trailing bibliographic reference, e.g. «(Keller 2008)»
  // the short LR table names a list without its reference: "(Keller et al.)", "(… 2008)"
  let short = false;
  const noRef = (/** @type {unknown} */ n) => String(n).replace(short ? /\s*\([^)]*(?:\d{4}|et al\.?)[^)]*\)\s*$/ : /\s*\([^)]*\d{4}\)\s*$/, "");
  const MAXROWS = 3;
  // the lines of the box that opens on the peak (HR only): nothing when nothing matches
  /** @param {Bag[] | null | undefined} matches @param {Map<string, string> | null} [runs] @param {(s: any) => string} [esc] */
  function tipHtml(matches, runs, esc) {
    if (!matches || !matches.length) return "";
    const e = esc || ((/** @type {unknown} */ s) => String(s).replace(/[&<>"]/g, c => (/** @type {Record<string, string>} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }))[c]));
    const row = (/** @type {Bag} */ it) => {
      const ser = it.series && runs && runs.get(it.list + ":" + it.series.id + "#" + it.series.n);
      return `<div class="cont-row"><b>${e(it.name)}</b>${it.mzonly ? ` <span class="sm">${I18N.t("lst.mzOnly")}</span>` : ` <span class="sm">${e(it.adduct || "")}${it.formula ? ", " + e(it.formula.replace(/x(\d+)$/, " ×$1")) : ""}</span>`}<div class="sm">${I18N.t("lst.theoMz")} ${it.mz.toFixed(4)} · ${it.err >= 0 ? "+" : ""}${it.err.toFixed(1)} ppm · ${e(noRef(it.listName || it.list))}${ser ? ` · <b>${e(ser)}</b>` : ""}</div></div>`;
    };
    const shown = matches.slice(0, MAXROWS), more = matches.length - shown.length;
    return `<div class="cont"><div class="sm cont-h">${I18N.t("lst.compatible")}</div>${shown.map(row).join("")}${more > 0 ? `<div class="sm">${I18N.t("lst.more", { n: more })}</div>` : ""}</div>`;
  }

  // The CSV of a list is read in Rust (reflist/1, `mzlab-cli db ref-list`): the same items and the same line-numbered errors on the site, in the app and in the CLI.
  /** @param {string} text @param {string} [name] @returns {Promise<Bag>} */
  async function readCsv(text, name) {
    const r = await fetch("api/reflist", { method: "POST", body: JSON.stringify({ csv: String(text), name: name || "" }) });
    const j = await r.json();
    if (!j || j.error || !Array.isArray(j.items)) throw Object.assign(new Error("reflist"), { key: (j && j.error && j.error.key) || "err.reflist.request" });
    return j;
  }
  // the text of a row error: «Line 7: …»
  const rowErr = (/** @type {Bag} */ e) => I18N.t("lst.err.line", { line: e.line, text: I18N.t(e.key, { value: e.value, field: e.field }) });
  // the template people start from: parsed by the same Rust reader (test_liste_csv)
  const TEMPLATE = "mz,name,formula,polarity,adduct,note\n100.1234,Example A,,+,,only the m/z is known\n,Example B,C6H12O6,,[M+H]+,the m/z is computed from the formula\n,Example C,C6H12O6,-,,negative: [M-H]- is used\n";

  // a text a spreadsheet would run as a formula gets the leading ' of csv_safe.rs; the Rust reader takes it off again
  const csvCell = (/** @type {unknown} */ v) => { const s = String(v), t = typeof v === "string" && /^[=+\-@\t\r]/.test(s) ? "'" + s : s; return /[",;\r\n]/.test(t) ? '"' + t.replace(/"/g, '""') + '"' : t; };
  const csvOut = (/** @type {Bag[]} */ rows) => "mz,name,formula,polarity,note\n" + rows.map((/** @type {Bag} */ r) => [r.mz, r.name, r.formula, r.polarity === 1 ? "positive" : r.polarity === -1 ? "negative" : "both", r.note].map(csvCell).join(",")).join("\n") + "\n";

  // Creates the list object for laboratory contaminants
  const labList = (/** @type {Bag[] | null | undefined} */ rows) => ({
    id: "laboratorio",
    name: I18N.t("lst.lab.name"),
    source: I18N.t("lst.user.of"),
    license: I18N.t("lst.user.of"),
    builtin: false,
    items: (rows || []).map((/** @type {Bag} */ r, /** @type {number} */ i) => ({
      id: "lab" + i,
      name: r.name || `m/z ${r.mz}`,
      cls: I18N.t("lst.lab.cls"),
      formula: r.formula || null,
      adduct: r.adduct || I18N.t("lst.lab.observed"),
      z: 1,
      mz: +r.mz,
      pol: r.polarity || 0,
      series: null,
      source: r.note || "laboratorio",
      mzonly: !r.formula
    }))
  });

  // Creates the list object for an uploaded user suspect list
  function userList(/** @type {string} */ id, /** @type {string} */ name, /** @type {string} */ filename, /** @type {Bag[] | null | undefined} */ rows, /** @type {number} */ compounds) {
    const items = (rows || []).map((/** @type {Bag} */ r, /** @type {number} */ i) => {
      let mz = r.mz;
      // Default to [M+H]+ for positive or [M-H]- for negative if formula is known and adduct is not
      let adduct = r.adduct;
      if (!adduct) adduct = "";
      return {
        id: (id || "usr") + "_" + i,
        name: r.name || (r.formula ? r.formula : `m/z ${mz}`),
        cls: I18N.t("lst.user.source"),
        formula: r.formula || null,
        adduct,
        z: 1,
        mz: mz ? +mz : 0,
        pol: r.pol || r.polarity || 0,
        series: null,
        source: name || filename || I18N.t("lst.user.name"),
        mzonly: !r.formula
      };
    }).filter((/** @type {Bag} */ x) => x.mz > 0);

    return {
      id: id || ("usr_" + Date.now()),
      name: name || filename || I18N.t("lst.user.name"),
      filename: filename || "",
      source: I18N.t("lst.user.source"),
      license: I18N.t("lst.user.of"),
      builtin: false,
      info: { url: null, doi: null, version: null, date: new Date().toISOString().slice(0, 10), source_known: true, provenance: filename || "", compounds, classes: 0 },
      items
    };
  }

  const KEY_ROWS = NOMI.KEY("contaminants"),
    KEY_ON = NOMI.KEY("contaminants.on"),
    KEY_LISTS = NOMI.KEY("lists.active");
  const IDB_STORE = "user_lists";

  const ST = /** @type {{ lists: any[], userLists: any[], idx: any, loading: Promise<void> | null, err: any, runs: WeakMap<object, any> }} */ ({
    lists: [],           // built-in lists (/api/contaminants: Keller 2008)
    userLists: [],       // lists uploaded by the user from CSV, persisted in IndexedDB
    idx: null,
    loading: null,
    err: null,
    runs: new WeakMap()
  });

  const rd = (/** @type {string} */ k, /** @type {unknown} */ d) => { try { const v = localStorage.getItem(k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } };
  const wr = (/** @type {string} */ k, /** @type {unknown} */ v) => { try { localStorage.setItem(k, JSON.stringify(v)); return true; } catch (e) { return false; } };
  const isOn = () => rd(KEY_ON, false) === true;

  // Exclusions (HR only): hide a compatible peak from the lists and the tables, never change the data. Stored in the browser, the same for every file.
  const KEY_EXCL = NOMI.KEY("contaminants.excluded");
  const exclKinds = ["entry", "cls", "list"];
  // names of the stored object (user data: do not rename)
  const FLD = /** @type {Record<string, string>} */ ({ entry: "voc" + "i", cls: "class" + "i", list: "list" + "e" });
  let /** @type {Record<string, string[]> | null} */ exclCache = null;
  const exclRead = () => {
    if (exclCache) return exclCache;
    const o = rd(KEY_EXCL, {}) || {}, /** @type {Record<string, string[]>} */ r = {};
    exclKinds.forEach(k => { r[k] = Array.isArray(o[FLD[k]]) ? o[FLD[k]].filter((/** @type {unknown} */ x) => typeof x === "string") : []; });
    return (exclCache = r);
  };
  const exclSave = (/** @type {Record<string, string[]>} */ e) => { const /** @type {Bag} */ o = {}; exclKinds.forEach(k => { o[FLD[k]] = e[k]; }); wr(KEY_EXCL, o); if (typeof redrawAll === "function") redrawAll(); };
  const voceKey = (/** @type {Bag} */ it) => it.list + ":" + it.id + (it.series ? "#" + it.series.n : "");
  const classKey = (/** @type {Bag} */ it) => it.clsKey || it.cls || "";
  const keyFor = (/** @type {string} */ kind, /** @type {Bag} */ it) => kind === "entry" ? voceKey(it) : kind === "cls" ? classKey(it) : it.list;
  const isExcluded = (/** @type {Bag} */ it) => { const e = exclRead(); return e.entry.includes(voceKey(it)) || (!!classKey(it) && e.cls.includes(classKey(it))) || e.list.includes(it.list); };
  function exclSet(/** @type {string} */ kind, /** @type {string} */ key, /** @type {boolean} */ on) {
    if (!exclKinds.includes(kind) || !key) return;
    const e = exclRead(), a = e[kind], i = a.indexOf(key);
    if (on && i < 0) a.push(key); else if (!on && i >= 0) a.splice(i, 1); else return;
    exclSave(e);
  }
  // saved with the session: the stored object as is; restoring adds what the browser does not have yet
  const exclExport = () => { const e = exclRead(), /** @type {Bag} */ o = {}; exclKinds.forEach(k => { o[FLD[k]] = e[k].slice(); }); return o; };
  function exclImport(/** @type {Bag | null | undefined} */ o) {
    if (!o || typeof o !== "object") return;
    const e = exclRead(); let ch = false;
    exclKinds.forEach(k => (Array.isArray(o[FLD[k]]) ? o[FLD[k]] : []).forEach((/** @type {unknown} */ x) => { if (typeof x === "string" && !e[k].includes(x)) { e[k].push(x); ch = true; } }));
    if (ch) exclSave(e);
  }
  function exclReset() { exclCache = { entry: [], cls: [], list: [] }; exclSave(exclCache); }
  const exclItems = () => { const e = exclRead(); return exclKinds.flatMap(k => e[k].map((/** @type {string} */ key) => ({ kind: k, key }))); };
  // the compatible entries of a peak: vis = those not excluded (the peak keeps its mark); hid = there are some, and all are excluded (the peak is hidden)
  const split = (/** @type {Bag[]} */ ms) => { const vis = ms.filter((/** @type {Bag} */ x) => !isExcluded(x)); return { vis, hid: ms.length > 0 && !vis.length }; };
  function setOn(/** @type {unknown} */ v) { wr(KEY_ON, !!v); document.querySelectorAll("#lst-cont-signs").forEach(el => { el.checked = !!v; }); if (typeof redrawAll === "function") redrawAll(); }
  const LAB_MAX = 5000;                                              // rows taken from one imported CSV: the rest is named in the toast, never dropped silently
  const labRows = () => { const r = rd(KEY_ROWS, []); return Array.isArray(r) ? r.filter(x => x && x.mz > 0) : []; };
  const saveRows = (/** @type {Bag[]} */ rows) => { if (!wr(KEY_ROWS, rows)) return false; reindex(); if (typeof redrawAll === "function") redrawAll(); return true; };

  // One short connection per operation, closed when its transaction ends: an idle one would block the reset's deleteDatabase.
  function idbOpen() {
    return new Promise(async res => {
      if (typeof indexedDB === "undefined") return res(null);
      try {
        // the schema is written once (qqq-db.js)
        const { DB_NAME, DB_VER, upgrade, whenBlocked } = await import("./qqq-db.js");
        const req = indexedDB.open(DB_NAME, DB_VER);
        req.onupgradeneeded = () => upgrade(req.result);
        req.onsuccess = () => { const db = req.result; db.onversionchange = () => db.close(); res(db); };
        req.onerror = () => res(null);
        whenBlocked(req, () => window.dispatchEvent(new Event("mzlab:db-blocked")));     // browser.js shows the same message as for the engine's own open
      } catch (_) { res(null); }
    });
  }

  async function idbRun(/** @type {IDBTransactionMode} */ mode, /** @type {(s: IDBObjectStore) => IDBRequest} */ fn) {
    const db = await idbOpen();
    if (!db) return undefined;
    try {
      return await new Promise(res => {
        try {
          const t = db.transaction(IDB_STORE, mode), r = fn(t.objectStore(IDB_STORE));
          t.oncomplete = () => res(r.result);
          t.onerror = t.onabort = () => res(undefined);
        } catch (_) { res(undefined); }
      });
    } finally { db.close(); }
  }
  const idbGetUserLists = async () => (await idbRun("readonly", s => s.getAll())) || [];
  const idbSaveUserList = (/** @type {Bag} */ list) => idbRun("readwrite", s => s.put(list));
  const idbDeleteUserList = (/** @type {string} */ id) => idbRun("readwrite", s => s.delete(id));

  // Per-list switches exist only when there are two or more lists (the built-in ones are Keller, the additives and the personal-care list); a single list is always on, whatever an old stored choice says
  const activeMap = () => (ST.lists.length + ST.userLists.length < 2 ? {} : rd(KEY_LISTS, {}));

  function reindex() {
    const act = activeMap();
    const all = [...ST.lists, labList(labRows()), ...ST.userLists];
    ST.idx = buildIndex(all, act);
    ST.runs = new WeakMap();
  }

  // Loads the built-in lists; a failed read is not final (the index stays usable with the user lists and the read is tried again on the next
  // ready(), or from ensure() at most every RETRY_MS). IndexedDB never holds the built-in lists back: past IDB_WAIT_MS they go ahead without the user ones.
  const RETRY_MS = 5000, IDB_WAIT_MS = 4000;
  let errAt = 0;
  function load() {
    const p1 = (typeof J === "function") ? J("api/contaminants").then((/** @type {Bag} */ j) => { ST.lists = (j.lists || []).filter((/** @type {Bag} */ l) => l.background !== false);  /* target lists (the pesticides) live in the regulatory lists, not here */ ST.err = null; }).catch((/** @type {unknown} */ e) => { ST.err = e; errAt = Date.now(); }) : Promise.resolve();
    const p2 = Promise.race([idbGetUserLists(), new Promise(res => setTimeout(() => res(null), IDB_WAIT_MS))]).then(u => { if (u) ST.userLists = u; }).catch(() => {});
    ST.loading = Promise.all([p1, p2]).then(() => { reindex(); ST.loading = null; });
  }
  function ensure() {
    if (ST.loading) return ST.idx;
    if (!ST.idx || (ST.err && Date.now() - errAt > RETRY_MS)) load();
    return ST.idx;
  }

  const ready = async () => {
    if (!ST.loading && ST.err) load();               // the caller waits for an answer: read again now
    else ensure();
    if (ST.loading) await ST.loading;
  };
  /** True when the built-in lists could not be read (the index then holds the user lists only). */
  const failed = () => !!ST.err;

  // For high resolution spectra only: tooltip box on hover. null if switch is off or NOT high resolution.
  function forSpec(/** @type {number[]} */ mzs, /** @type {number[]} */ ys, /** @type {string | number | null | undefined} */ polarity, /** @type {number} */ ppm) {
    if (!isOn()) return null;
    return {
      tip(/** @type {number} */ m) {
        const idx = ensure(); if (!idx) return "";
        let runs = ST.runs.get(mzs);
        if (!runs || runs.ppm !== ppm) {
          const top = maxOf(ys, 0), /** @type {number[]} */ sel = [];
          mzs.forEach((/** @type {number} */ x, /** @type {number} */ i) => { if (ys[i] >= top * 0.01) sel.push(x); });
          runs = { ppm, map: seriesRuns(idx, polarity, sel, ppm) };
          ST.runs.set(mzs, runs);
        }
        return tipHtml(find(idx, polarity, m, ppm), runs.map);
      },
      match: (/** @type {number} */ m) => (ST.idx ? find(ST.idx, polarity, m, ppm) : []),
      state(/** @type {number} */ m) { const ms = ST.idx ? find(ST.idx, polarity, m, ppm) : []; const s = split(ms); return { vis: s.vis, hid: s.hid, all: ms }; }
    };
  }

  // Entries of the lists the user uploaded (never the built-in ones) that match an m/z; null when none was uploaded (the table of the reference difference shows its list column only then)
  const hasUser = () => ST.userLists.length > 0;
  function userMatches(/** @type {number} */ mz, /** @type {string | number | null | undefined} */ polarity, /** @type {number} */ ppm) {
    if (!ST.userLists.length) return null;
    const idx = ST.idx || ensure(); if (!idx) return null;
    const ids = new Set(ST.userLists.map(u => u.id));
    return find(idx, polarity, mz, ppm).filter(x => ids.has(x.list));
  }

  // m => true when the m/z matches a Keller 2008 entry; null while the lists load. Independent of the global contaminant switch: it serves "remove contaminants" of a spectrum.
  function keller(/** @type {string | number | null | undefined} */ polarity, /** @type {number} */ ppm) {
    const idx = ST.idx || ensure(); if (!idx) return null;
    return (/** @type {number} */ m) => hasMatch(idx, polarity, m, ppm, "keller");
  }

  // Peak tables (HR): compatible entries of an m/z, split into shown and hidden-by-exclusion; null if the switch is off
  function compat(/** @type {number} */ mz, /** @type {string | number | null | undefined} */ polarity, /** @type {number} */ ppm) {
    const idx = ST.idx || ensure(); if (!idx || !isOn()) return null;
    const ms = find(idx, polarity, mz, ppm), s = split(ms);
    return { vis: s.vis, hid: s.hid, all: ms };
  }

  // Summary text for formulas / library matches: "name (adduct, ±ppm)"
  function textFor(/** @type {number} */ mz, /** @type {string | number | null | undefined} */ polarity, /** @type {number} */ ppm) {
    const idx = ST.idx || ensure(); if (!idx || !isOn()) return "";
    const m = find(idx, polarity, mz, ppm).filter(x => !isExcluded(x)); if (!m.length) return "";
    return m.slice(0, 2).map(x => `${x.name} (${x.adduct || I18N.t("lst.mzOnly")}${x.formula ? ", " + x.formula.replace(/x(\d+)$/, " ×$1") : ""}; ${x.err >= 0 ? "+" : ""}${x.err.toFixed(1)} ppm)`).join("; ") + (m.length > 2 ? " " + I18N.t("lst.textMore", { n: m.length - 2 }) : "");
  }

  function addLab(/** @type {number} */ mz, /** @type {Bag} */ o = {}) {
    const rows = labRows();
    rows.push({ mz: +mz, name: o.name || "", formula: o.formula || "", polarity: o.polarity || 0, note: o.note || "" });
    return saveRows(rows);
  }

  // Quick dialog to add peak to laboratory contaminants
  async function askAdd(/** @type {number} */ mz, /** @type {string | number | null | undefined} */ polarity) {
    const name = typeof ask === "function" ? await ask(I18N.t("lst.askAdd", { mz: (+mz).toFixed(4) }), `m/z ${(+mz).toFixed(4)}`) : "";
    if (name === null || name === undefined) return;
    const ok = addLab(mz, { name, polarity: polarity === "positive" ? 1 : polarity === "negative" ? -1 : 0 });
    if (typeof toast === "function") toast(I18N.t(ok ? "lst.added" : "lst.lab.saveFailed"));
  }

  // The laboratory list is the «My lab» section of the Contaminants window (liste-lab.js): what that module needs from the stored rows
  const labApi = { rows: labRows, save: saveRows, add: addLab, csv: csvOut, readCsv: (/** @type {string} */ text) => readCsv(text), max: LAB_MAX };
  const openLab = () => open({ lab: true });
  function wireLab(/** @type {HTMLElement} */ container, /** @type {boolean} */ show) {
    const elLab = /** @type {HTMLDetailsElement} */ (container.querySelector("#lst-lab"));
    elLab.addEventListener("toggle", () => { if (elLab.open) import("./liste-lab.js").then(m => m.mount(/** @type {HTMLElement} */ (container.querySelector("#lst-lab-box")), labApi)).catch(() => {}); });      // drawn again at every opening: the rows may have changed
    if (show) elLab.open = true;
  }

  // Adds a user list from CSV text. Rows with an error are never imported silently: without `partial` a CSV with errors adds nothing and answers its errors.
  /** @param {string} filename @param {string} text @param {string} [customName] @param {boolean} [partial] @returns {Promise<{list: Bag | null, errors: Bag[], valid: number}>} */
  async function addUserListFromCsv(filename, text, customName, partial) {
    const j = await readCsv(text);
    if ((j.errors.length && !partial) || !j.items.length) return { list: null, errors: j.errors, valid: j.items.length };
    const name = customName || (filename ? filename.replace(/\.[^/.]+$/, "") : I18N.t("lst.user.name"));
    const id = "usr_" + Date.now() + "_" + Math.random().toString(36).slice(2, 7);
    const uList = userList(id, name, filename, j.items, j.compounds);
    ST.userLists.push(uList);
    await idbSaveUserList(uList);
    reindex();
    if (typeof toast === "function") toast(I18N.t("lst.user.added", { name, n: uList.items.length }));
    return { list: uList, errors: j.errors, valid: j.items.length };
  }

  // Renames a user list (the name is the list's label in the chips, the table and the peak boxes)
  async function renameUserList(/** @type {string} */ id, /** @type {string} */ name) {
    const L = ST.userLists.find(x => x.id === id), n = String(name || "").trim();
    if (!L || !n) return;
    L.name = n;
    L.items.forEach((/** @type {Bag} */ it) => { it.source = n; });
    await idbSaveUserList(L);
    reindex();
  }

  // Delete user list
  async function deleteUserList(/** @type {string} */ id) {
    ST.userLists = ST.userLists.filter(x => x.id !== id);
    await idbDeleteUserList(id);
    reindex();
    if (typeof toast === "function") toast(I18N.t("lst.user.removed"));
  }

  // Toggle active list
  function toggleListActive(/** @type {string} */ id, /** @type {boolean} */ active) {
    const act = rd(KEY_LISTS, {});
    act[id] = active;
    wr(KEY_LISTS, act);
    reindex();
    if (typeof redrawAll === "function") redrawAll();
  }

  // The panel is liste-panel.js, fetched at the first opening; `drawn`: the table is in place (the drawer holds the panel unpainted until then)
  /** @type {((container: HTMLElement, opt: Bag) => Bag | undefined) | null} */
  let panel = null;
  function mount(/** @type {HTMLElement} */ container, /** @type {Bag} */ opt = {}) {
    if (!container) return;
    ensure();
    const drawn = /** @type {Promise<unknown>} */ (loadScript("liste-panel.js")).then(() => (panel ||= LISTE_PANEL({ KEY_LISTS, ST, TEMPLATE, activeMap, addUserListFromCsv, arrays, deleteUserList, ensure, exclItems, exclReset, exclSet, filterOf, isOn, lookup, rd, ready, renameUserList, rowErr, setOn, toggleListActive, wireLab, noRef, setShort: (/** @type {boolean} */ v) => { short = v; } }))(container, opt)?.drawn);
    return { drawn };
  }

  // Opens the reference lists: the Liste panel of the drawer in the Dati view, the large reference dialog #refdlg elsewhere
  function open(/** @type {Bag} */ opt = {}) {
    ensure();
    if (window.BARRA && BARRA.isDataView()) {
      BARRA.setTab("lists", opt);
      return;
    }
    // outside the Dati view the lists open in the large reference dialog (tables.js), like the Periodic table
    QQQRef.open("lists", opt);
  }

  // the actions of the spectrum menu (registry actions/1): the lists of contaminants, the known ones at this m/z (high resolution), add a laboratory contaminant
  if (typeof AZIONI !== "undefined") {
    const S = ["spec"], T = I18N.t.bind(I18N);
    AZIONI.register({ id: "spec.contLists", group: "cont", views: S, menu: false, available: (/** @type {Bag} */ c) => c.has, name: () => T("ctx.spec.contLists"), run: (/** @type {Bag} */ c) => open({ mz: c.m, polarity: c.pol, hr: !!c.a?.hrp }) });
    AZIONI.register({ id: "spec.known", group: "cont", views: S, rows: (/** @type {Bag} */ c) => {
      const kn = c.a?.hrp && c.has && isOn() && c.a.cont ? c.a.cont.match(c.m) : [];
      return kn.length ? [{ name: T("ctx.spec.known", { name: kn[0].name, adduct: kn[0].adduct || T("ctx.spec.knownOnlyMz"), err: (kn[0].err >= 0 ? "+" : "") + kn[0].err.toFixed(1), more: kn.length > 1 ? T("ctx.spec.knownMore", { n: kn.length - 1 }) : "" }), dim: true, info: true, run: () => {} }] : [];
    } });
    AZIONI.register({ id: "spec.addLab", group: "cont", views: S, menu: false, visible: (/** @type {Bag} */ c) => !!c.a?.hrp, available: (/** @type {Bag} */ c) => c.has, name: () => T("ctx.spec.addLab"), run: (/** @type {Bag} */ c) => askAdd(c.m, c.pol) });
  }
  return {
    tolDa,
    buildIndex,
    find,
    findNominal,
    hasMatch,
    seriesRuns,
    tipHtml,
    readCsv,
    renameUserList,
    csvOut,
    labList,
    userList,
    addUserListFromCsv,
    deleteUserList,
    toggleListActive,
    forSpec, keller, hasUser, userMatches,
    textFor,
    compat, isExcluded, keyFor, exclSet, exclReset, exclExport, exclImport, exclItems, split,
    ensure,
    ready,
    failed,
    isOn,
    setOn,
    openLab,
    lab: labApi,
    askAdd,
    addLab,
    labRows,
    mount,
    open,
    openSearch: open
  };
})();

if (typeof module !== "undefined") module.exports = LISTE;
if (typeof window !== "undefined") window.LISTE = LISTE;

// Only the built-in lists. A foreground open shares each module's pending read.
// Cancel queued work on navigation, never abort a read the panel may now need.
function scheduleLibraryLists() {
  const page = /** @type {Window & { LEGGERA?: { on(): boolean, known: Promise<void> }, MZLAB_DESKTOP?: boolean }} */ (window);
  const nav = /** @type {Navigator & { connection?: { saveData?: boolean } }} */ (navigator);
  let gone = false;
  let cancel = () => {};
  const allowed = () => !gone && !document.hidden && nav.onLine && !nav.connection?.saveData && !page.LEGGERA?.on();
  const warm = () => {
    if (!allowed()) return;
    // Fail independently. The panel still offers the normal foreground controls.
    import("./libreria-contaminanti.js").then(m => { if (allowed()) return m.prepare(); }).catch(() => {});
    if (!page.MZLAB_DESKTOP) import("./libreria-normative.js").then(m => { if (allowed()) return m.prepare(); }).catch(() => {});
  };
  const schedule = async () => {
    try { await page.LEGGERA?.known; } catch (_) { return; }
    for (let n = 0; n < 60 && !window.qqReady && !gone; n++) await new Promise(r => setTimeout(r, 500));      // after the engine: on a slow link these two downloads would delay it
    if (!allowed()) return;
    const idle = typeof window.requestIdleCallback === "function" && typeof window.cancelIdleCallback === "function";
    const id = idle ? window.requestIdleCallback(warm) : window.setTimeout(warm, 2000);
    cancel = () => { if (idle) window.cancelIdleCallback(id); else window.clearTimeout(id); };
  };
  window.addEventListener("pagehide", () => { gone = true; cancel(); }, { once: true });
  if (document.readyState === "complete") schedule();
  else window.addEventListener("load", schedule, { once: true });
}
if (typeof document !== "undefined" && typeof window.addEventListener === "function") scheduleLibraryLists();
