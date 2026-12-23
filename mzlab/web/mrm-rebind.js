// @ts-strict
// A saved MRM or SIM integration names its trace by the number of the chromatogram in the file (`m|place|id`) and carries the masses of its transition (`ion`). A file read again by a newer
// reader can have other numbers: a channel that was merged with another one is now apart. Each integration is checked once against the file it opened with, and moves to its own
// transition; one that has none stays in the saved work, not drawn, and a notice says so. A hidden trace follows its masses in the same way. Page only: no engine route, no CLI command. Loaded by explore.js when such integrations open.
/** @typedef {Record<string, any>} Bag */
const KEY = /^(m\|\d+\|)(\d+|none)$/, MASSES = /^\d+(\.\d+)?(>\d+(\.\d+)?( #\d+)?)?$/, TOL = 0.005, NONE = "none";      // a record without masses is left as it is
const done = /** @type {WeakMap<object, object>} */ (new WeakMap());      // integration -> the file it was checked on

/** The same transition: equal text, or masses equal within TOL (a fragment written with fewer digits); the number of a second channel of those masses (`#2`, absent in older work) is no mass. @param {string} a @param {string} b */
function sameIon(a, b) {
  if (a === b) return true;
  const [m, n] = [a, b].map(x => String(x).replace(/ #\d+$/, "").split(">").map(Number));
  return m.length === n.length && m.every((x, i) => x > 0 && Math.abs(x - n[i]) <= TOL + 1e-9);
}
/** The number of the trace that owns `it`, or null: the one it names when masses and time agree, else the only one that agrees. With `sum`, it was
 * perhaps drawn on the sum of two channels: when two fit, none is chosen.
 * @param {Bag} it @param {{ id: any, ion: string, rt: ArrayLike<number> }[]} list @param {boolean} [sum] */
export function traceOf(it, list, sum = false) {
  const mid = (it.a + it.b) / 2, own = list.filter(t => sameIon(it.ion, t.ion)), held = own.filter(t => t.rt.length && mid >= t.rt[0] && mid <= t.rt[t.rt.length - 1]);
  const id = KEY.exec(it.key)?.[2], named = held.find(t => String(t.id) === id);
  if (named && !(sum && held.length > 1)) return named.id;
  if (held.length === 1) return held[0].id;
  const exact = sum ? [] : held.filter(t => t.ion === it.ion);
  return exact.length === 1 ? exact[0].id : null;
}
/** The hidden traces of a file (`key: masses`) on their own transitions: the one named when its masses agree, else the only one with those masses; without one nothing is hidden. A record of an older version (`key: true`) has no masses and stays.
 * @param {Bag} hid @param {number} k @param {{ id: any, ion: string }[]} list */
export function hiddenOf(hid, k, list) {
  const out = /** @type {Bag} */ ({});
  for (const [key, ion] of Object.entries(hid)) {
    const m = KEY.exec(key); if (!m || m[1] !== `m|${k}|` || typeof ion !== "string") { out[key] = ion; continue; }
    const own = list.filter(t => sameIon(ion, t.ion)), t = own.find(t => String(t.id) === m[2]) || (own.length === 1 ? own[0] : null);
    if (t) out[m[1] + t.id] = ion;
  }
  return out;
}
const wants = (/** @type {Bag} */ it) => KEY.test(it.key || "") && !it.batch && MASSES.test(it.ion || "") && done.get(it) !== E.files[it.k];

/** A Shimadzu `.lcd` read by mzLab: the app keeps its name, the site opens an mzML made from it, which names its source and who made it. @param {number} k */
async function isLcd(k) {
  const lcd = (/** @type {string} */ s) => /\.lcd(#|$)/i.test(s); if (lcd(E.files[k].file)) return true;
  const j = await J(`api/fileinfo?k=${k}`); return !!j.source_files?.some(lcd) && !!j.conversion?.some((/** @type {string} */ c) => /mzlab/i.test(c));
}
/** Checks the integrations of the open panels that were not checked yet. @param {(k: number) => Promise<Bag[]>} load the transitions of a file @param {(t: Bag) => string} ionOf the masses as an integration writes them */
export async function run(load, ionOf) {
  const jobs = /** @type {Map<number, { p: any, it: Bag }[]>} */ (new Map());
  for (const p of E.panels) for (const it of p.ints || []) if (wants(it)) jobs.set(it.k, (jobs.get(it.k) || []).concat({ p, it }));
  for (const p of E.panels) for (const [key, ion] of Object.entries(p.hid || {})) { const m = KEY.exec(key), k = m && +key.split("|")[1]; if (k != null && typeof ion === "string" && !jobs.has(k)) jobs.set(k, []); }
  const touched = new Set(), lost = /** @type {Map<string, number>} */ (new Map());
  for (const [k, group] of jobs) {
    const file = E.files[k]; if (!file) continue;
    let list, lcd = false; try { list = (await load(k)).map(t => ({ id: t.id, ion: ionOf(t), rt: t.rt })); if (group.some(g => g.it.old)) lcd = await isLcd(k); } catch (_) { continue; }      // no answer: nothing is moved, the next opening checks again
    if (E.files[k] !== file) continue;                                                              // the list changed meanwhile: its own check follows
    for (const p of E.panels) { const hid = p.hid && hiddenOf(p.hid, k, list); if (hid && JSON.stringify(hid) !== JSON.stringify(p.hid)) { p.hid = hid; touched.add(p); } }
    for (const { p, it } of group) {
      if (it.k !== k || !p.ints.includes(it)) continue;
      const id = traceOf(it, list, lcd && !!it.old) ?? NONE, key = it.key.replace(KEY, `$1${id}`);
      done.set(it, file); if (!lcd) delete it.old;      // a copy converted by an older version still holds the sums: the mark stays for the day the file is read again
      const own = list.find(t => t.id === id)?.ion; if (own && own !== it.ion && own.replace(/ #\d+$/, "") === it.ion) { it.ion = own; touched.add(p); }      // drawn on the second channel of its masses, when the two had one name
      if (id === NONE) lost.set(file.label, (lost.get(file.label) || 0) + 1);
      if (key === it.key) continue;
      if (p.intf === it.key) p.intf = id === NONE ? "" : key;
      it.key = key; touched.add(p);
    }
  }
  touched.forEach(p => draw(p)); if (touched.size) uiSave();
  if (lost.size) toast(I18N.t("int.trace.lost", { files: [...lost].map(([f, n]) => `${f} (${n})`).join(", ") }));
}
