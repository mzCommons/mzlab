// @ts-check
// @ts-strict
// The traces of a sample (TIC, BPC, transitions, lamps) asked once (site only): the index builder asks them of its session of the readers module, and for the entry of the file the engine asks them again of
// a session of its own, which would decode every scan a second time to sum the same TIC and BPC. The builder notes the answers, they come with its result (`told`), and the sessions of the engine
// (lettore-esterno.js) give them as they are. They go by the copies the sample is read from (`toldKey` of rust-nativo.js, carried by the `read` of a session) and by the number of the sample.

/** @typedef {{ c: number, list: string, by: [string, string][] }} Told what a session answered for sample `c`: `chromatograms`, then id and `chromatogram` of each */
const MOST = 16 << 20;      // characters kept at once, all the samples together: a trace that does not fit is asked again

/** @param {boolean} builder it notes what the module answers; else it answers with what it was given */
export function createTold(builder) {
  /** @type {Map<string, Map<string, string>>} */
  const kept = new Map(), at = (/** @type {string} */ k, /** @type {number} */ c) => k + "#" + c;
  const size = (/** @type {Map<string, string>} */ m) => { let n = 0; for (const t of m.values()) n += t.length; return n; };
  let noted = /** @type {Told | null} */ (null), room = 0;
  return {
    /** the two questions of a session that reads through `read`; `ask` is the module's own answer @param {any} read */
    of(read) {
      const k = /** @type {string | undefined} */ (read.told), held = (/** @type {number} */ c, /** @type {string} */ id) => k ? kept.get(at(k, c))?.get(id) : undefined;
      noted = null;
      return {
        list(/** @type {number} */ c, /** @type {() => string} */ ask) {
          const t = held(c, "") ?? ask();
          if (builder && noted?.c !== c) { noted = { c, list: t, by: [] }; room = MOST - t.length; }
          return t;
        },
        trace(/** @type {number} */ c, /** @type {string} */ id, /** @type {() => string} */ ask) {
          const t = held(c, id) ?? ask();
          if (noted?.c === c && t.length <= room && !noted.by.some(x => x[0] === id)) { noted.by.push([id, t]); room -= t.length; }
          return t;
        },
      };
    },
    /** what the builder noted of its last session, given once */
    out() { const t = noted; noted = null; return t; },
    /** the traces of sample `c` of `k`, in place of those it had; null: none any more @param {string} k @param {number} c @param {Told | null | undefined} t */
    give(k, c, t) {
      kept.delete(at(k, c)); if (!t || t.c !== c) return;
      const m = new Map(t.by); m.set("", t.list); let held = size(m);
      for (const o of kept.values()) held += size(o);
      for (const [q, o] of kept) { if (held <= MOST) break; kept.delete(q); held -= size(o); }      // the oldest go
      kept.set(at(k, c), m);
    },
    clear: () => kept.clear(),
  };
}
