// @ts-strict
// A saved MRM or SIM integration names its trace by the number of the chromatogram in the file (`m|place|id`) and carries the masses of its transition (`ion`). A file read again by a newer
// reader can have other numbers: a channel that was merged with another one is now apart. Each integration is checked once against the file it opened with, and moves to its own
// transition; one that has none stays in the saved work, not drawn, and a notice says so. Page only: no engine route, no CLI command. Loaded by explore.js when such integrations open.
/** @typedef {Record<string, any>} Bag */
const KEY = /^(m\|\d+\|)(\d+|none)$/, MASSES = /^\d+(\.\d+)?(>\d+(\.\d+)?)?$/, TOL = 0.005, NONE = "none";      // a record without masses is left as it is
const done = /** @type {WeakMap<object, object>} */ (new WeakMap());      // integration -> the file it was checked on

/** The same transition: equal text, or masses equal within TOL (a fragment written with fewer digits). @param {string} a @param {string} b */
function sameIon(a, b) {
  if (a === b) return true;
  const m = String(a).split(">").map(Number), n = String(b).split(">").map(Number);
  return m.length === n.length && m.every((x, i) => x > 0 && Math.abs(x - n[i]) <= TOL + 1e-9);
}
/** The number of the trace that owns `it`, or null: the one it names when masses and time agree, else the only one that agrees. An `old` one (file-index.js markOld)
 * was perhaps drawn on the sum of two channels: when two fit, none is chosen.
 * @param {Bag} it @param {{ id: any, ion: string, rt: ArrayLike<number> }[]} list */
export function traceOf(it, list) {
  const mid = (it.a + it.b) / 2, own = list.filter(t => sameIon(it.ion, t.ion)), held = own.filter(t => t.rt.length && mid >= t.rt[0] && mid <= t.rt[t.rt.length - 1]);
  const id = KEY.exec(it.key)?.[2], named = held.find(t => String(t.id) === id);
  if (named && !(it.old && held.length > 1)) return named.id;
  if (held.length === 1) return held[0].id;
  const exact = it.old ? [] : held.filter(t => t.ion === it.ion);
  return exact.length === 1 ? exact[0].id : null;
}
const wants = (/** @type {Bag} */ it) => KEY.test(it.key || "") && !it.batch && MASSES.test(it.ion || "") && done.get(it) !== E.files[it.k];

/** Checks the integrations of the open panels that were not checked yet. @param {(k: number) => Promise<Bag[]>} load the transitions of a file @param {(t: Bag) => string} ionOf the masses as an integration writes them */
export async function run(load, ionOf) {
  const jobs = /** @type {Map<number, { p: any, it: Bag }[]>} */ (new Map());
  for (const p of E.panels) for (const it of p.ints || []) if (wants(it)) jobs.set(it.k, (jobs.get(it.k) || []).concat({ p, it }));
  const touched = new Set(), lost = /** @type {Map<string, number>} */ (new Map());
  for (const [k, group] of jobs) {
    const file = E.files[k]; if (!file) continue;
    let list; try { list = (await load(k)).map(t => ({ id: t.id, ion: ionOf(t), rt: t.rt })); } catch (_) { continue; }      // no answer: nothing is moved, the next opening checks again
    if (E.files[k] !== file) continue;                                                              // the list changed meanwhile: its own check follows
    for (const { p, it } of group) {
      if (it.k !== k || !p.ints.includes(it)) continue;
      const id = traceOf(it, list) ?? NONE, key = it.key.replace(KEY, `$1${id}`);
      done.set(it, file); delete it.old;
      if (id === NONE) lost.set(file.label, (lost.get(file.label) || 0) + 1);
      if (key === it.key) continue;
      if (p.intf === it.key) p.intf = id === NONE ? "" : key;
      it.key = key; touched.add(p);
    }
  }
  touched.forEach(p => draw(p)); if (touched.size) uiSave();
  if (lost.size) toast(I18N.t("int.trace.lost", { files: [...lost].map(([f, n]) => `${f} (${n})`).join(", ") }));
}
