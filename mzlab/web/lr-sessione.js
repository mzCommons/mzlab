// @ts-strict
// Helpers of lr.js about the list of the files of a session.

const BASE = { sample: "sample", t0: "sample", blank: "blank", dark: "sample", infusion: "sample", std: "standard", calibration: "standard", qc: "sample" };

/** The notebook lists the items of the session: the parts of a mixed file ("name.mzML#MS1") come back as the file, once. An entry of samples/1 (notebook v2,
 *  `kind`, `time_min`, ...) gives the fields the engine knows (type, time, concentration, replicate); the labels are the ones of `labels` (`ui.files`). */
export function sessionFiles(items, ok, labels = []) {
  const seen = new Set(), lab = new Map((Array.isArray(labels) ? labels : []).filter(x => x && x.file).map(x => [x.file, x.label]));
  return (Array.isArray(items) ? items : []).filter(x => x && x.file)
    .map(x => (x.kind ? { file: x.file, label: lab.get(x.file) ?? null, type: BASE[x.kind] || "sample", time: x.time_min, conc: x.concentration, cunit: x.concentration_unit ?? "mg/L", rep: x.rep, sha256: x.sha256 } : x))
    .map(x => (String(x.file).includes("#") ? { ...x, file: String(x.file).split("#")[0], label: null } : x))
    .filter(x => ok(x.file) && !seen.has(x.file) && seen.add(x.file));
}

/** The notebook as it is stored, or the newer copy kept at pagehide (nb-pendiente.js). @param {(m: any) => Promise<any>} rpc @returns {Promise<any>} */
export async function storedNotebook(rpc) {
  const kv = JSON.parse(JSON.parse((await rpc({ op: "lr_kv_get", key: "notebook" })).info).value || "{}");
  return (typeof NBP !== "undefined" && NBP.peek(kv)) || kv;
}

/** The tags of the parts a saved work names for the file `name` ("x.mzML#MS2"), open or waiting: the engine opens it with them, even where it now reads it
 *  as one item (a Thermo SRM run). `page`: the notebook of the page, read from the storage while the page has not. @param {(m: any) => Promise<any>} rpc @param {any} page @param {string} name */
export async function savedParts(rpc, page, name) {
  let nb = page;
  if (!nb?.session) try { nb = await storedNotebook(rpc); } catch (_) { nb = null; }      // a broken notebook never stops the program
  const all = [...(nb?.session || []), ...(nb?.ui?.away?.session || [])].map(e => String(e?.file || ""));
  return all.filter(f => f.startsWith(name + "#")).map(f => f.slice(name.length + 1));
}

/** Ends the removals whose page went away before the copy was freed (the 6 s of the undo, lista-file.js). Without this the next save forgets that the file was removed and the file is back.
 *  A file with a part still in the session stays, and so does one whose undo another tab still offers: that tab holds the lock `mzlab-undo:<name>`.
 *  @param {any} nb the saved notebook @param {string[]} names the stored files @param {(name: string) => Promise<any>} free @returns {Promise<string[]>} the files freed */
export async function endRemovals(nb, names, free) {
  const src = (/** @type {any} */ l) => (Array.isArray(l) ? l : []).filter(x => x && x.file).map(x => String(x.file).split("#")[0]), all = Array.isArray(nb.ui?.files) ? nb.ui.files : [];
  const gone = new Set(src(all.filter((/** @type {any} */ x) => x && x.gone))), live = new Set([...src(nb.session), ...src(all.filter((/** @type {any} */ x) => x && !x.gone))]);
  const L = typeof navigator !== "undefined" && navigator.locks, /** @type {string[]} */ out = [];
  for (const n of names) if (gone.has(n) && !live.has(n)) {
    const go = async () => { try { await free(n); out.push(n); } catch (_) { /* in use: the row shows it, unticked */ } };
    if (L) await L.request("mzlab-undo:" + n, { ifAvailable: true }, l => l ? go() : undefined); else await go();
  }
  return out;
}

/** The items the engine makes of a file. `sha256`: the content a saved work knew (the engine answers with it when it is this file, also for a folder listed in another order); when another file has the name now, what the work says is not about it and the file is read as a new one.
 *  @param {(m: any) => Promise<any>} rpc @param {any} r @returns {Promise<any[]>} */
export async function itemsOf(rpc, { file, sha256, ...sample }) {
  const made = async (/** @type {any} */ x) => JSON.parse((await rpc({ op: "lr_items", name: file, sample: x })).info);
  const out = await made({ ...sample, sha256 }), now = out[0]?.info.sha256;
  return now && sha256 && now !== sha256 ? made({ saved: sample.saved }) : out;
}

/** The items of the session in the order of `names`: the index of a file in the engine is its place in the list of the page. @param {any[]} items @param {string[]} names */
export function inOrder(items, names) {
  const at = new Map(names.map((n, i) => [n, i]));
  return [...items].sort((a, b) => (at.get(a.file) ?? names.length) - (at.get(b.file) ?? names.length));
}

/** a run with no mass spectra, only the traces of a detector (UV, FID): it has no resolution, so it goes with both @param {any} e */
export const onlyTraces = e => e?.kind === "pda" || e?.kind === "analog";

/** True when the names are of both resolutions (a list opened file by file is judged before its first file replaces the session). A file whose entry (`lr_entry`) is not split in parts
 *  is judged by the entry's `hr` (the same facts as its one item); only a mixed file asks the engine for its items, whose parts can differ in resolution. */
export async function mixesResolutions(rpc, names, ok, entry = /** @type {(n: string) => any} */ (() => null)) {
  const kinds = new Set();
  for (const n of names) {
    if (!ok(n)) continue;
    const e = entry(n); if (onlyTraces(e)) continue;
    if (e && typeof e.hr === "boolean" && !(Array.isArray(e.mixed) && e.mixed.length > 1)) kinds.add(e.hr);
    else kinds.add(JSON.parse((await rpc({ op: "lr_items", name: n, sample: {} })).info).some(it => it.hr));
  }
  return kinds.size > 1;
}
