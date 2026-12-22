// The notebook of two tabs joined by the dates of its fields: nb-pendiente.js (the real file, run in node). Prints one JSON object. See tests/test_nb_join.py.
import vm from "node:vm";
import { readFileSync } from "node:fs";
const store = new Map();
globalThis.localStorage = { getItem: k => store.has(k) ? store.get(k) : null, removeItem: k => store.delete(k), setItem: (k, v) => store.set(k, v) };
globalThis.NOMI = { KEY: k => "mzlab." + k };
vm.runInThisContext(readFileSync(new URL("../mzlab/web/nb-pendiente.js", import.meta.url), "utf8") + "\nglobalThis.NBP = NBP; globalThis.NBLWW = NBLWW;");
const left = q => store.set("mzlab.nbpending", JSON.stringify(q)), take = nb => NBP.take(nb, j => j), out = {};
const stored = { _v: 2, _t: 50, _f: { "*": 5, drawIon: 50, ui: 20 }, drawIon: "a2", drawName: "b1", ui: 1, ket: "k" };

left({ _v: 2, _t: 40, _f: { "*": 5, drawIon: 30, drawName: 40 }, drawIon: "a1", drawName: "b2", ui: 1, ket: "k" });
out.peek = NBP.peek(stored)?.drawName; out.closed_tab = take(stored); out.removed = store.size;
left({ _t: 40, _f: { "*": 5, ket: 40 }, drawIon: "a1" }); out.deleted = take(stored);
left({ _t: 50, _f: { ...stored._f }, drawIon: "a2" }); out.arrived = take(stored);
left({ _t: 40, _f: { "*": 5, ui: 40 }, ui: 9 }); out.after_reset = take({ _t: 60, ket: "k" });
left({ _t: 70, ui: 9 }); out.old_newer = take(stored); left({ _t: 40, ui: 9 }); out.old_older = take(stored);
NBP.keep(JSON.stringify({ _t: 90, _f: { ui: 90 }, ui: 9 })); out.own = NBP.peek(stored);
out.stamp = [NBLWW.stamp({ _t: 7 }, ["ui"], 9), NBLWW.stamp({ _t: 9, _f: { "*": 7, ui: 9 } }, ["ket"], 11)];
console.log(JSON.stringify(out));
