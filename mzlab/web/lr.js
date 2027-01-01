// @ts-strict
// The files and the session of the browser version, answered by the Rust engine. browser.js asks this module: upload, the list of the files, the session (explore, meta, remove, new), the state and the notebook are answered here, from the
// scan table and the index that the Rust engine reads (rust-worker.js, `lr_*` operations; files and indexes live in OPFS, archivio.js).
// What this module cannot answer it returns null for: browser.js then answers with the error `err.route.unavailable`.
//
// The answers have the JSON of mzlab/api.py, the reference of the tests (tests_e2e/e2e_lr.py, tests/golden/).
const VERSION = "1.4.3";                 // mzlab.__version__ (tests/test_lr_version.py keeps the two equal)
const WORKDIR = "/work/sessione";
const METHOD = /\.(dam|exp|lcm)$/i, ACCEPT = /\.(mzml|dam|exp|lcm)$/i;

// the developer text that Python's UserError carries for the errors of /api/formula (the page translates the key)
const formulaText = ({ error_key: k, params: p = /** @type {any} */ ({}) }) => ({
  "err.formula.empty": "empty formula",
  "err.formula.unreadable": `cannot read the formula '${p.formula}'`,
  "err.formula.element": `unknown element '${p.element}' in '${p.formula}'`,
  "err.formula.parens": `unbalanced parentheses in '${p.formula}'`,
  "err.adduct.unknown": `unknown adduct '${p.adduct}'`,
  "err.iso.element": `no isotope data for '${p.symbol}'`,
  "err.iso.adductTooMany": "the adduct removes more atoms than there are",
}[k] || k);

import { originRoute } from "./lr-origin.js"; import { functionsGet, functionsSet, lockMassSet } from "./lr-functions.js";
import { engineRoute, statRoute } from "./lr-map.js";
import { createMethodRoutes } from "./lr-method.js";
import { endRemovals, inOrder, itemsOf, mixesResolutions, onlyTraces, sessionFiles } from "./lr-sessione.js";
import { RESET_FILES } from "./qqq-db.js";
import { W } from "./nativo-fasi.js";
import { validaMzml } from "./valida-mzml.js";
import { retryLost } from "./engine-recupera.js";

/** @type {Map<string, any>} */
const earlyTics = new Map();
async function readEarlyScan(/** @type {(m: any) => Promise<any>} */ rpc, /** @type {string} */ name, /** @type {{ k?: number, rt?: number, parent?: number }} */ q) {
  const apex = earlyTics.get(name)?.apex;      // read with the TIC: its scan and, from the table of an mzML (`k`), the first MS2 of it
  if (apex && q.k == null && (q.parent == null ? q.rt === apex.rt : q.parent === apex.k)) return (q.parent == null ? apex.buf : apex.child) || null;
  return rpc({ op: "natscan", name, ...q }).then(r => r.buf || null, () => null);
}

// the warm-up (riscalda.js) asks the engine to copy and index a file of the pointed folder ahead; the answer says why it did nothing, if so. Never an error for the page.
async function warmRun(rpc, n, blob) {
  try { return JSON.parse((await rpc({ op: "lr_warm", name: n, blob, mtime: /** @type {any} */ (blob).lastModified || 0 })).info || "{}"); } catch (_) { return { skipped: "failed" }; }
}
/** the engine's answer to «is this file warm already?»: { files, missing, cause } when its copy and index are there, else null */
async function warmClaim(rpc, /** @type {string} */ n, /** @type {Blob} */ blob) {
  try { const r = await rpc({ op: "lr_warm_claim", name: n, blob, mtime: /** @type {any} */ (blob).lastModified || 0 }), j = JSON.parse(r.info || "{}"); return j.hit ? { files: r.files, missing: j.missing || 0, cause: j.cause || "", short: j.short || 0 } : null; } catch (_) { return null; }
}

// Copies into the browser storage at once in a drop (the engine's copy gate, rust-carica.js createCopyGate): COPIES by default, so the first file of the list gets the disk
// and its chart comes first (two at once: the earliest first chart that keeps the whole batch within +5 %, data-loading.md); «?copie=N» or localStorage «mzlab.dev.copies» = N
// chooses another number, 0 = every copy at once (the behaviour before the gate). Logged once.
const COPIES = 2;
let copiesK = /** @type {number | null} */ (null);
function copiesOf() {
  if (copiesK != null) return copiesK;
  let v = null, from = "default";
  try { v = new URLSearchParams(location.search).get("copie"); if (v != null) from = "?copie"; } catch (_) { /* no address */ }
  if (v == null) try { v = localStorage.getItem("mzlab.dev.copies"); if (v != null) from = "localStorage"; } catch (_) { /* storage blocked */ }
  const n = v == null || !/^\d+$/.test(v.trim()) ? COPIES : Math.min(64, +v);
  copiesK = n; console.info(`mzlab: copies at once ${n || "all"} (${from}; ?copie=0 = all at once)`);
  return n;
}

/** after the first sample or work in the browser storage: ask the browser to keep it (archivio.js). Never awaited; the app keeps its work in a folder */
const keepStored = () => { if (!W.MZLAB_DESKTOP) import("./archivio.js").then(m => m.persistOnce()).catch(() => {}); };

/** the page shows how far the loading of `name` has got (event mzlab-index, shell.js upload); `p` = { done, total } scans of the sample, `wait` = queued for a free builder */
const tellIndex = (/** @type {string} */ name, /** @type {number} */ frac, /** @type {string | undefined} */ phase, /** @type {any} */ p = {}) => {
  if (p && p.early_tic) earlyTics.set(name, p.early_tic);
  if (phase === "open" || frac >= 1) earlyTics.delete(name);
  const trace = p.early_tic;
  window.dispatchEvent(new CustomEvent("mzlab-index", { detail: { name, frac, phase, done: p.done || 0, total: p.total || 0, linear: !!p.linear, wait: !!p.wait, copies: p.copies || 0, early_tic: trace?.apex ? { rt: trace.rt, y: trace.y, tic: trace.tic } : trace || null } }));
};
/** an mzML's whole-file fraction from its stage (mzmlFrac, progresso.js: each stage weighs its measured cost); a stage it does not know (a queued notice) counts as nothing */
const mzF = (/** @type {number} */ size, /** @type {string} */ phase, /** @type {number} */ local) => { const f = /** @type {any} */ (globalThis).mzmlFrac; return f ? f(size, phase, local) : 0; };
/** The app's data folder could not be read, written or was damaged (`err.store.*` in the engine error `raw`), or a module did not download: the user reads it in the message area, never only a failed request. */
function told(/** @type {(key: string, params?: any) => void} */ notify, /** @type {string} */ raw) {
  try { const j = JSON.parse(raw); if (/^(err\.store\.|errori\.load$)/.test(j.error_key)) notify(j.error_key, j.params || {}); } catch (_) { /* not an engine error */ }
}
/** Why the conversion of a vendor file lost something (`losses.cause` of its read report): the index of the converted mzML, which is whole, cannot say it. */
function convertedCause(/** @type {string} */ name) {
  try {
    const l = JSON.parse(window.LETTORI_MOD?.report?.get(name) || "{}").losses;
    // only chromatograms were damaged (`Losses::shown_cause`): the row counts them, not scans
    if (l?.traces && l.read === l.declared && l.cause === "warn.file.damaged") return "warn.file.damagedTrace";
    return l?.cause === "warn.file.truncated" && l.read === l.declared ? "warn.file.cutEnd" : l?.cause || "";
  } catch (_) { return ""; }
}
/** The causes the file list says although every scan was read: an archive with a member missing or damaged, a file copied in text mode, one that ends early. */
const BROKEN = new Set(["warn.file.checksum", "warn.file.memberMissing", "warn.file.textCopy", "warn.file.cutEnd", "warn.waters.noCalibration", "warn.bruker.profileLost", "warn.raw.zeroedBlock"]);
/** cause of a loss (`Losses::cause`) -> text of the row of the file; one cause a line, by format @type {Record<string, string>} */
const NOTE_KEYS = {
  "warn.raw.eventsRefused": "conv.row.noEvent",
  "warn.raw.damaged": "conv.row.damaged",
  "warn.file.damaged": "conv.row.damaged",
  "warn.file.invalidPeak": "conv.row.unreadLines",
  "warn.file.unreadLines": "conv.row.unreadLines",
  "warn.file.damagedTrace": "conv.row.damagedTrace",
  "warn.file.cutEnd": "conv.row.cutEnd",
  "warn.file.arrayWidth": "conv.row.arrayWidth",
  "warn.wiff.noMasses": "conv.row.noMasses",
  "warn.wiff.directory": "conv.row.wiffParts",
  "warn.raw.headerRebuilt": "conv.row.headerRebuilt",
  "warn.raw.detectorLost": "conv.row.detectorLost",
  "warn.file.memberMissing": "conv.row.memberMissing",
  "warn.file.checksum": "conv.row.checksum",
  "warn.file.textCopy": "conv.row.textCopy",
  "warn.agilent.damaged": "conv.row.leftOut",
  "warn.agilent.noPeaks": "conv.row.noPeaks",
  "warn.agilent.noProfile": "conv.row.noProfile",
  "warn.agilent.massCal": "conv.row.massCal",
  "warn.waters.noCalibration": "conv.row.watersCalibration",
  "warn.file.settingsCut": "conv.row.settingsCut",
  "warn.raw.trailerLost": "conv.row.trailerLost",
  "warn.raw.noIndex": "conv.row.noIndex",
  "warn.bruker.noCalibration": "conv.row.noCalibration",
  "warn.file.noCalibration": "conv.row.noCalibration",
  "warn.shimadzu.profile": "conv.row.profileUnread",
  "warn.profile.noRoom": "conv.row.profileNoRoom",
  "warn.profile.reduced": "conv.row.profileReduced",
  "warn.bruker.recalibration": "conv.row.recalibration",
  "warn.bruker.profileLost": "conv.row.brukerProfile",
  "warn.raw.zeroedBlock": "conv.row.zeroedBlock",
};
/** What the reads lost, kept with the session's files: after a reload the file list still says it. */
const lossStore = (/** @type {(m: any) => Promise<any>} */ rpc, /** @type {Map<string, number>} */ missing, /** @type {Map<string, string>} */ causes, /** @type {Map<string, {size: number, sha256: string}>} */ files, /** @type {Map<string, number>} */ short = new Map()) => ({
  pending: new Map(),
  async load(/** @type {Set<string>} */ failed) {
    this.pending.clear();
    // Older pages rewrite "partial" with only the causes they know. Keep cut ends apart.
    for (const key of ["partialEnd", "partial"]) try {
      const v = JSON.parse(JSON.parse((await rpc({ op: "lr_kv_get", key })).info).value || "{}");
      for (const [n, [miss, cause, size, sha, part]] of Object.entries(v)) {
        // Preserve the original identity through unrelated saves until the next boot.
        if (key === "partialEnd" && failed.has(n)) { this.pending.set(n, [miss, cause, size, sha]); continue; }
        // An older page may have replaced a file without touching partialEnd.
        const file = files.get(n);
        if (key === "partialEnd" && (!file || file.size !== size || file.sha256 !== sha)) continue;
        missing.set(n, miss); causes.set(n, cause); short.set(n, part || 0);
      }
    } catch (_) { /* one unreadable record does not hide the other */ }
  },
  async save() {
    const partial = new Map(), partialEnd = new Map(this.pending);
    for (const [n, miss] of missing) {
      const cause = causes.get(n) || "";
      if (!miss && cause === "warn.file.cutEnd") {
        const file = files.get(n);
        if (file) partialEnd.set(n, [miss, cause, file.size, file.sha256]);
      } else if (miss || BROKEN.has(cause)) partial.set(n, short.get(n) ? [miss, cause, 0, "", short.get(n)] : [miss, cause]);
    }
    await Promise.all(Object.entries({ partial, partialEnd }).map(async ([key, entries]) => {
      try { await rpc({ op: "lr_kv_set", key, value: JSON.stringify(Object.fromEntries(entries)) }); } catch (_) { /* a full disk: the notice lasts until the reload */ }
    }));
  },
});
const base = (/** @type {any} */ n) => String(n || "").split(/[\\/]/).pop() || "";
/** App.safe_name: the name of a file we accept, or null. */
const safeName = (/** @type {any} */ name) => {
  const n = base(name).trim();
  if (!n || n.startsWith(".") || !ACCEPT.test(n)) return null;
  return n.replace(/[\x00-\x1f<>:"|?*]/g, "_");
};
/** The file each converted sample was made from (a .mzXML, a maker's file a module wrote as mzML), kept with the session's files: list name -> name of the file or folder opened. A sample read as it is has it in its entry (`source`, rust-worker.js `lr_entry`). */
const madeFrom = (/** @type {(m: any) => Promise<any>} */ rpc) => {
  /** @type {Record<string, string>} */ let from = {};
  const save = async () => { try { await rpc({ op: "lr_kv_set", key: "sources", value: JSON.stringify(from) }); } catch (_) { /* a full disk: known until the reload */ } };
  return {
    of: (/** @type {string} */ n) => from[n] || "",
    async load() { try { from = JSON.parse(JSON.parse((await rpc({ op: "lr_kv_get", key: "sources" })).info).value || "{}"); } catch (_) { from = {}; } },
    /** `src`: how the module wrote `n` (conversione.js `CONV.sources`), nothing for a file opened as it is */
    async note(/** @type {string} */ n, /** @type {any} */ src) {
      const name = src ? String(src.mem?.[0]?.name || "").split("/")[0] : "";
      if (name === (from[n] || "")) return;
      if (name) from[n] = name; else delete from[n];
      await save();
    },
  };
};
/** Rebuild the file list before checking the identity of saved cut-end warnings. */
/** The original given again for a row whose copy is cut: the copy is written again, its index was built from this very file. False for another file. */
async function restoreCut(rb, rpc, files, cut, name, blob) {
  const r = await rpc({ op: "lr_restore", name, blob });
  if (!JSON.parse(r.info).same) return false;
  for (const [n, f] of r.files || []) rb.noteUpload(n, f);
  files.set(name, JSON.parse((await rpc({ op: "lr_entry", name })).info));
  return cut.delete(name) || true;
}
async function restoreEntries(rb, rpc, files, r, cut) {
  const list = JSON.parse(r.info), failed = /** @type {Set<string>} */ (new Set());
  for (const [name, file] of r.files || []) rb.noteUpload(name, file);
  for (const f of list) {
    if (METHOD.test(f.name)) continue;                                           // a method: read on demand
    if (!/\.mzml$/i.test(f.name)) continue;
    try {                                                                           // a file whose index was lost (a stopped upload) is indexed again
      if (f.nat && rb.markNative) rb.markNative(f.name);                            // a sample of a maker's file: «Download .mzML» makes its mzML
      if (!f.indexed) await rpc({ op: "lr_index", name: f.name });
      files.set(f.name, JSON.parse((await rpc({ op: "lr_entry", name: f.name })).info));
      if (f.cut) cut.add(f.name);
    } catch (_) { failed.add(f.name); }
  }
  return failed;
}
export function createLr({ rb, notify = () => {} }) {
  const files = new Map();               // name -> row of App.files() (as an object)
  let ended = 0, items = null;                      // Item.info() of every item (objects), null = no session
  let hr = false, lr = false;            // the kinds of file in the session: the two cannot be mixed
  const mr = createMethodRoutes({ rpc: m => rpc(m), json: (o, st) => json(o, st), items: () => items });      // the methods (.dam) and how the items were acquired
  const missing = new Map(), causes = new Map(), cut = new Set(), short = new Map();      // short: the listed scans of `missing` that are not whole      // name -> scans its index lacks (a truncated data file, `build_mzidx_native`) and why (`Losses::cause`: a .raw may hold them without their event; noteKey = the row text then, not a cut file): for the row of the loading, not part of the row of App.files()
  const origins = madeFrom(m => rpc(m));
  const api = { files, cut, restore: (/** @type {string} */ n, /** @type {Blob} */ b) => restoreCut(rb, rpc, files, cut, n, b), sourceOf: (/** @type {string} */ n) => { const f = base(n).split("#")[0]; return files.get(f)?.source || origins.of(f); }, missing, short, causes, broken: (/** @type {string} */ n) => cut.has(n) || BROKEN.has(causes.get(n) || ""), noteKey: (/** @type {string} */ n) => cut.has(n) ? "conv.row.storedCopy" : NOTE_KEYS[causes.get(n) || ""] || "", earlyTics, earlyScan: (/** @type {string} */ name, /** @type {{ k?: number, rt?: number, parent?: number }} */ q) => readEarlyScan(m => rpc(m), name, q), earlyTic: (/** @type {string} */ name) => earlyTics.get(name) };
  const rpc = async (msg, onp) => {
    const tr = /** @type {any} */ (window).MZLAB_TRACE, t0 = tr ? performance.now() : 0;      // tests: where the time goes
    const r = await rb.rpc(msg, onp);
    if (tr) tr.push(`rpc ${msg.op} ${msg.name || ""} ${Math.round(performance.now() - t0)}ms${r.error ? " ERR " + r.error : ""}`);
    if (r.dead || r.error) throw Object.assign(new Error(r.error || "engine lost"), { raw: r.error, dead: !!r.dead, lost: !!r.dead && !r.error });
    return r;
  };
  const losses = lossStore(m => rpc(m), missing, causes, files, short), json = (/** @type {any} */ obj, status = 200) => ({ status, text: JSON.stringify(obj) });
  const fail = (key, params = {}, text = key, status = 400) => json({ error: text, error_key: key, params }, status);
  const sorted = () => [...files.values()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  const state = () => ({ error: null, phase: "start", app: true, workdir: WORKDIR, files: sorted(), methods: mr.list(), version: VERSION });
  const session = () => ({ session: items, app: true, workdir: WORKDIR, files: sorted(), methods: mr.list(), version: VERSION, commit: "dev" });
  const num = v => (v === null || v === undefined || v === "" ? null : Number(v));

  api.reset = async (scope = "all") => { const a = await rpc(scope === "files" ? { op: "lr_clear", scope, drop: RESET_FILES } : scope === "cold" ? { op: "lr_clear", keep: true } : { op: "lr_clear" }); files.clear(); missing.clear(); short.clear(); causes.clear(); cut.clear(); losses.pending.clear(); mr.clear(); items = null; hr = lr = false; if (rb.clearNative) rb.clearNative(); return !JSON.parse(a.info || "{}").stay; }; api.reorder = (/** @type {string[]} */ names) => { if (items) { items = inOrder(items, names); rb.noteOrder({ samples: items.map(it => ({ file: it.file })) }); } };      // reorder: the list of the page was put in another order (file-index.js). "files": the reset «Files» finished by the new page (?riparti=file); RESET_FILES travels along for the desktop app's native store. False = the desktop app could not put the last session aside (a full disk): nothing was cleared, the page opens it

  const methodsAgain = () => mr.refresh().catch((/** @type {any} */ e) => told(notify, e.raw));      // their module may not download (no connection): files and notebook open all the same, the next request tries again

  api.boot = async (fresh) => {                                          // fresh: «start from scratch» (the database may be held by another tab: it is not read)
    const r = await retryLost(rb, () => rpc({ op: "lr_boot", fresh }));
    if (!fresh) await origins.load();
    const failed = await restoreEntries(rb, rpc, files, r, cut);
    if (!fresh) await losses.load(failed);
    await methodsAgain();
    if (fresh) return;
    try {
      const kv = JSON.parse(JSON.parse((await rpc({ op: "lr_kv_get", key: "notebook" })).info).value || "{}"), nb = (typeof NBP !== "undefined" && NBP.peek(kv)) || kv;  // a newer copy kept at pagehide (nb-pendiente.js) wins: its files open
      ended = (await endRemovals(nb, [...files.keys()], async n => { await rpc({ op: "lr_remove", name: n }); files.delete(n); })).length; if (ended) await methodsAgain();
      const list = sessionFiles(nb.session, f => safeName(f) && files.has(safeName(f)), nb.ui && nb.ui.files);
      if (list.length) await explore({ samples: list });
    } catch (e_) { items = null; hr = lr = false; told(notify, /** @type {any} */ (e_).raw); }      // a broken notebook never stops the program
  };

  async function upload(name, blob) {
    const n = safeName(name);
    if (!n) return fail("err.file.notAccepted", { name }, `file type not accepted: ${name}`);
    const nat = /** @type {any} */ (blob).mzlabNat || null, gz = !!(/** @type {any} */ (blob).mzlabGz);      // a sample of a maker's file (nativo.js): its members go to the browser storage with it; gz: a .mzML.gz the worker inflates into OPFS (rust-carica.js putGz)
    let fase = "copy";                                                 // where it fails, for the diagnosis (diagnosi.js): copy → index → open
    try {                                                              // lr_put and lr_index report how far they have got: the page shows it (event mzlab-index, shell.js upload)
      const hit = nat || gz || !/\.mzml$/i.test(n) ? null : await warmClaim(rpc, n, blob), put = hit || await rpc({ op: "lr_put", name: n, blob, nat, gz, copies: copiesOf(), rank: typeof CONVROWS !== "undefined" ? CONVROWS.rank(name) : -1 }, nat ? p => tellIndex(n, W.copy * p.frac, "read", p) : p => tellIndex(n, mzF(blob.size, "load", p.frac), "load", p));
      if (nat && rb.markNative) rb.markNative(n);
      for (const [nm, file] of put.files || []) rb.noteUpload(nm, file);
      if (METHOD.test(n)) await mr.refresh();                          // a method: no index, the worker reads it when asked
      else { fase = "index"; if (!nat && !hit) tellIndex(n, mzF(blob.size, "start", 0), "start");      /* the copy is over: the next stage starts */ const made = hit || await rpc({ op: "lr_index", name: n, cen: false }, p => tellIndex(n, nat ? p.frac : mzF(p.size || blob.size, p.phase, p.frac), p.phase, p)), ix = hit || JSON.parse(made.info || "{}"); for (const [nm, file] of made.files || []) rb.noteUpload(nm, file);      /* files: the index did not fit beside the copy, the file is read in place */
        fase = "open"; cut.delete(n); if (!nat && !hit) tellIndex(n, mzF(blob.size, "list", 0), "list"); files.set(n, JSON.parse((await rpc({ op: "lr_entry", name: n })).info)); const had = missing.get(n); missing.set(n, (ix.missing || 0) + (window.LETTORI_MOD?.missing?.get(n) || 0)); short.set(n, (ix.cause === "warn.file.damaged" ? ix.missing : ix.short || 0) + (window.LETTORI_MOD?.short?.get(n) || 0)); /* a damaged mzML keeps the row of every scan */ const was = causes.get(n) || ""; causes.set(n, ix.cause || window.LETTORI_MOD?.causes?.get(n) || convertedCause(n)); if (losses.pending.delete(n) || had || missing.get(n) || BROKEN.has(was) || BROKEN.has(causes.get(n) || "")) await losses.save(); await origins.note(n, nat || typeof CONV === "undefined" ? null : CONV.sources.get(n)); }
    } catch (e_) { const e = /** @type {Lanciato} */ (e_);
      let key = "err.engine.index", params = {}; try { const j = JSON.parse(e.raw); key = j.error_key || key; params = j.params || {}; } catch (__) { const _ = /** @type {Lanciato} */ (__); /* not an engine error */ }
      const raw = String(e && (e.raw || e.message || e) || "").slice(0, 600);      // the original text for the diagnosis (the page cuts paths out)
      if (key === "err.load.cancelled" || key === "err.file.gone" || /^error\.quota/.test(key)) { try { await rpc({ op: "lr_remove", name: n }); } catch (_) { /* nothing was kept */ } files.delete(n); }      // «Cancel», no room, or a file that changed while it was read: no half file stays to fill the browser and be indexed at the next start
      return fail(key, { name: n, ...(key === "error.memoryBudget" ? {} : { fase }), ...params, tappa: fase, raw }, `cannot read the file: ${n}`);      // a memory refusal keeps its own phase (or none: I18N.err picks the text by it); `tappa` is where the loading stopped, for the diagnosis
    } finally { earlyTics.delete(n); }      // the index ends below 100%: the early TIC is not needed once the real one is served
    keepStored();
    return json({ files: sorted(), methods: mr.list() });
  }

  async function explore(body) {
    const list = Array.isArray(body.samples) ? body.samples : [];
    const rows = [];
    for (const s of list) {
      const n = safeName(s.file);
      if (!n) return fail("err.file.notAccepted", { name: s.file }, `file type not accepted: ${s.file}`);
      if (!files.has(n)) return fail("err.session.fileNotFound", { name: n }, `file not found: ${n}`);
      rows.push({ file: n, label: s.label ?? null, type: s.type ?? "sample", time: num(s.time), conc: num(s.conc), cunit: s.cunit ?? null, rep: s.rep ?? null, sha256: s.sha256 || "" });
    }
    if (!rows.length) return fail("err.session.noFiles", {}, "add at least one file");
    if (Array.isArray(body.all) && body.all.length > rows.length && !body.append && await mixesResolutions(rpc, body.all.map(safeName), n => n && files.has(n), n => files.get(n))) return fail("err.hr.mix", {}, "low- and high-resolution files cannot be mixed");
    const add = [], appended = !!(body.append && items);
    let h = appended ? hr : false, l = appended ? lr : false;
    for (const r of rows) {
      const out = await itemsOf(rpc, r);
      for (const it of out) add.push(it.info);
      if (out.every(it => onlyTraces(it.info))) continue;
      if (out.some(it => it.hr)) h = true; else l = true;
      if (h && l) return fail("err.hr.mix", {}, "low- and high-resolution files cannot be mixed");
    }
    items = appended ? items.concat(add) : add;
    hr = h; lr = l;
    rb.noteExplore({ append: appended, samples: (appended ? add : items).map(it => ({ file: it.file })) });     // one slot per ITEM (a mixed file has several), in the order of the session; a file added keeps the open indexes of the others
    return json(session());
  }

  function meta(body) {
    if (!items) return fail("err.session.none", {}, "no session open");
    let n = 0;
    for (const e of body.files || []) {
      const name = String(e.file || "");
      for (const it of items) {
        if (name !== it.file && name !== it.file.split("#")[0]) continue;
        if (["sample", "blank", "standard"].includes(e.type)) it.type = e.type;      // the roles of samples/1 (role, sub, tconf) travel with the item: the page reads them back with the session; for (const k of ["role", "sub", "tconf"]) if (k in e) it[k] = e[k];
        if ("time" in e) it.time = num(e.time);
        if ("conc" in e) it.conc = num(e.conc);
        if ("cunit" in e) it.cunit = e.cunit || null;
        if ("rep" in e) it.rep = String(e.rep || "").trim() || null;
        n++;
      }
    }
    return json({ changed: n });
  }

  async function remove(body) {
    const n = safeName(body.name);
    if (!n) return fail("err.file.notAccepted", { name: body.name }, `file type not accepted: ${body.name}`);
    await rpc({ op: "lr_remove", name: n });
    if (losses.pending.delete(n)) await losses.save();
    files.delete(n); earlyTics.delete(n); cut.delete(n); await methodsAgain();
    if (items) {
      items = items.filter(it => base(it.file.split("#")[0]) !== n);      // a mixed file's items are named `file#tag`
      if (!items.length) { items = null; hr = lr = false; }
    }
    // the files left are opened again at their new indexes (the page follows by name: reindexAfterFree) at the next request: «Remove all files» is a run of removals, and each one opened again files about to go
    rb.noteRemove(n); if (items) rb.noteOrder({ samples: items.map(it => ({ file: it.file })) }); else rb.noteExplore(null);
    return json({ files: sorted(), methods: mr.list() });
  }

  async function fresh(body) {
    items = null; hr = lr = false;
    earlyTics.clear();
    if (body.fresh) { await rpc({ op: "lr_clear" }); files.clear(); missing.clear(); short.clear(); causes.clear(); cut.clear(); losses.pending.clear(); mr.clear(); if (rb.clearNative) rb.clearNative(); }
    rb.noteNew(!!body.fresh);
    return json(state());
  }

  // Returns { status, text } or null (the route is unavailable: browser.js answers err.route.unavailable).
  api.handle = async (method, url, init) => {
    const u = new URL(url, "http://x/"), path = u.pathname.replace(/^\/?(\.\/)?/, "/");
    const text = () => (typeof init.body === "string" ? init.body : null);
    try {
      if (method === "GET") {
        if (path === "/api/state") return json(state());
        if (path === "/api/session") return json(ended ? { ...session(), ended } : session());      // `ended`: the page forgets the marks of the files removed before it (explore.js)
        { const r = await mr.get(path, u.searchParams); if (r !== undefined) return r; }          // method, analog traces, delay, PDA, gradient
        if (path === "/api/formula") {
          try { return { status: 200, text: (await rpc({ op: "lr_formula", f: u.searchParams.get("f") || "", adduct: u.searchParams.get("adduct") || "" })).info }; }
          catch (e_) { const e = /** @type {Lanciato} */ (e_); let j = null; try { j = JSON.parse(e.raw); } catch (_) { /* not an engine error */ } if (j && j.error_key) return json({ error: formulaText(j), error_key: j.error_key, params: j.params || {} }, 400); throw e; }
        }
        const chem = path === "/api/adduct_table" ? { op: "lr_adduct_table", f: u.searchParams.get("f") || "", obs: u.searchParams.get("obs") || "", tol: u.searchParams.get("tol") || "", delta: u.searchParams.get("delta") || "" }
          : path === "/api/ion_pattern" ? { op: "lr_ion_pattern", f: u.searchParams.get("f") || "", adduct: u.searchParams.get("adduct") || "", mass: u.searchParams.get("mass") || "" }
          : path === "/api/isotope_fine" ? { op: "lr_isotope_fine", query: "?" + u.searchParams.toString() } : null;
        if (chem) {
          try { return { status: 200, text: (await rpc(chem)).info }; }
          catch (e_) { const e = /** @type {Lanciato} */ (e_); let j = null; try { j = JSON.parse(e.raw); } catch (_) { /* not an engine error */ } if (j && j.error_key) return json({ error: formulaText(j), error_key: j.error_key, params: j.params || {} }, 400); throw e; }
        }
        if (path === "/api/origin") return await originRoute(u.searchParams, { rb, rpc, json, items });
        { const r = await engineRoute(path, u.searchParams, { rb, rpc, items }); if (r !== undefined) return r; }          // maps, composition, sub-formulas: the Rust engine from the indexes (null = unavailable)
        if (path === "/api/notebook") { const v = JSON.parse((await rpc({ op: "lr_kv_get", key: "notebook" })).info).value; return { status: 200, text: v || "{}" }; }
        if (path === "/api/spazio") return { status: 200, text: (await rpc({ op: "lr_space" })).info };  if (path === "/api/functions") return await functionsGet(rpc, safeName(u.searchParams.get("name") || ""));
        if (path === "/api/mzml_valida") {          // «Validate mzML»: the report of `mzlab-cli file validate --json` (the `valida` module in the browser, the native engine in the app)
          const n = safeName(u.searchParams.get("name") || ""), r = n ? await validaMzml(n, rpc) : null;
          return r === null ? fail("err.file.unknown", { detail: u.searchParams.get("name") || "" }) : { status: 200, text: r };
        }
        return null;
      }
      if (method !== "POST") return null;
      if (path === "/api/warm") { const wn = safeName(u.searchParams.get("name") || ""); return init.body instanceof Blob ? json(wn && /\.mzml$/i.test(wn) && !files.has(wn) ? await warmRun(rpc, wn, init.body) : { skipped: "loaded" }) : null; }
      if (path === "/api/upload") return init.body instanceof Blob ? (u.searchParams.get("as") === "method" && (await mr.uploadMeth(u.searchParams.get("name") || "", init.body, () => json({ files: sorted(), methods: mr.list() }))) || await upload(u.searchParams.get("name") || "", init.body)) : null;
      const t = text();
      if (path === "/api/spazio") return { status: 200, text: (await rpc({ op: "lr_space", free: u.searchParams.get("derivati") ? "derived" : true })).info };
      if (t === null) return null;
      { const r = await statRoute(path, t, { rpc }); if (r !== undefined) return r; }                       // the statistics of the series: the Rust engine, no file needed
      if (path === "/api/notebook") { await rpc({ op: "lr_kv_set", key: "notebook", value: t }); keepStored(); return json({ ok: true }); }
      const body = JSON.parse(t || "{}");
      { const r = await mr.post(path, body); if (r !== undefined) return r; }
      if (path === "/api/explore") return await explore(body);
      if (path === "/api/meta") return meta(body);
      if (path === "/api/functions" || path === "/api/lock-mass") {
        const env = { rpc, files, items: () => items, take: (/** @type {any[]} */ next) => { items = next; rb.noteExplore({ samples: next.map(it => ({ file: it.file })) }); } };
        return path === "/api/functions" ? await functionsSet(safeName(body.name), String(body.set || ""), env) : await lockMassSet(safeName(body.name), !!body.off, env);
      }
      if (path === "/api/remove") return (await mr.removeMeth(body.name, () => json({ files: sorted(), methods: mr.list() }))) || await remove(body);
      if (path === "/api/new") return await fresh(body);
      return null;
    } catch (e_) { const e = /** @type {Lanciato} */ (e_);
      let j = null; try { j = JSON.parse(e.raw); } catch (__) { const _ = /** @type {Lanciato} */ (__); /* not an engine error */ } told(notify, e.raw);
      if (j && j.error_key) return json({ error: j.error || j.error_key, error_key: j.error_key, params: j.params || {} }, 400);
      // not an engine error: a JS exception while serving a route that exists. It is a failure of the data (cause and original text in the diagnosis), never "route unavailable"
      const raw = String(e && e.message || e).slice(0, 600);
      return fail("err.load.failed", { fase: "decode", raw }, raw, 500);
    }
  };
  return api;
}
