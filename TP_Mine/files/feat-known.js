// What the workers of a Flow run measured on the files (`mzlab_feat::known`: the noise and the scatter of a section), shared between them: each .wasm has a memory of its own, and every
// step makes the recipe of each file again. The page (createFeatPool of feat-worker.js, flow-web-run.js) keeps the answers and sends with each message those the worker has not had.
// The outputs are the same with or without them.

/** the store of the page */
export function knownStore() {
  /** @type {Float64Array[]} */ const all = [];
  /** @type {WeakMap<object, number>} */ const told = new WeakMap();
  return {
    /** the answers a worker has not had, or undefined; `w` is the worker @param {object} w */
    next(w) { const at = told.get(w) || 0; told.set(w, all.length); return at < all.length ? all.slice(at) : undefined; },
    /** @param {Float64Array[] | undefined} list */
    add(list) { if (list) all.push(...list); },
  };
}

/** the side of a worker: `mods()` gives the .wasm modules it has loaded @param {() => any[]} mods */
export function knownHere(mods) {
  /** @type {Float64Array[]} */ const all = [];
  /** @type {Map<any, number>} */ const given = new Map();
  const each = (/** @type {(mod: any) => void} */ fn) => { for (const mod of new Set(mods())) if (mod && mod.known_put) fn(mod); };
  return {
    /** runs the job `fn` with the answers `list` that came with its message; what it measured goes in `known` of its result
     * @template {any} T @param {Float64Array[] | undefined} list @param {() => Promise<T> | T} fn @returns {Promise<T & { known?: Float64Array[] }>} */
    async around(list, fn) {
      if (list) all.push(...list);
      each(mod => { for (let k = given.get(mod) || 0; k < all.length; k++) mod.known_put(all[k]); given.set(mod, all.length); });
      const r = await fn(), out = /** @type {Float64Array[]} */ ([]);
      each(mod => { const k = mod.known_take(); if (k.length) out.push(k); });
      return Object.assign(/** @type {any} */ (r), out.length ? { known: out } : {});
    },
  };
}
