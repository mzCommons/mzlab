// @ts-strict
"use strict";
// Names of compounds in the formula fields (iso-form.js, xic-nomi.js). The reading of a name is the engine's (`read/1`, kind `name`: api/molecules/read over the
// catalogue, the molecules of the user and the active contaminant lists); this file hands it the lists and picks nothing. A name is only a way to fill the
// formula: a scored candidate input, never an identification.
const LISTENOMI = (() => {
  const post = async (/** @type {string} */ op, /** @type {Bag} */ body) => {
    const r = await fetch("api/molecules/" + op, { method: "POST", body: JSON.stringify(body) });
    if (!r.ok) throw new Error(`api/molecules/${op}: ${r.status}`);
    return r.json();
  };
  /** The index of liste.js the engine holds (a list switched on or off makes a new one). */
  let /** @type {any} */ given = null, /** @type {Promise<void> | null} */ giving = null;
  async function give() {
    // without the catalogue the names of the lists still work
    await Promise.all([LISTE.ready(), import("./molecules-archive.js").then(m => m.ready()).catch(() => {})]);
    const idx = LISTE.ensure(); if (!idx || idx === given) return;
    const /** @type {Map<string, Bag[]>} */ by = new Map();
    for (const { name, formula, adduct, listName } of [...idx.pos, ...idx.neg]) {
      if (!name || !formula) continue;
      const items = by.get(listName) || []; if (!items.length) by.set(listName, items);
      items.push({ name, formula, adduct });
    }
    await post("load", { lists: [...by].map(([name, items]) => ({ name, items })) });
    given = idx;
  }
  /** Resolves when the engine holds the molecules and the active lists. */
  const ready = () => giving || (giving = give().finally(() => { giving = null; }));
  /** The compounds a text may name, best first (`{name, formula, adduct, offset_da, source, exact}`); [] when it names none. */
  async function read(/** @type {string} */ text) {
    await ready();
    return /** @type {Bag[]} */ ((await post("read", { text })).readings || []);
  }
  /** The one compound with exactly this name, or null. A name that stands for compounds of different formula throws an error that lists them: the user picks. */
  async function one(/** @type {string} */ text) {
    const all = (await read(text)).filter(r => r.exact);
    if (new Set(all.map(r => r.formula)).size > 1) throw Object.assign(new Error(I18N.t("xic.nameMany", { names: all.map(r => `${r.name} (${r.formula})`).join(", ") })), { key: "xic.nameMany" });
    return all[0] || null;
  }
  /** The signed shift of a reading as it is typed («+16», «-18»), "" without one. */
  const shift = (/** @type {Bag} */ r) => (r.offset_da == null ? "" : (r.offset_da < 0 ? "-" : "+") + Math.abs(r.offset_da));
  return { read, one, shift, ready };
})();
