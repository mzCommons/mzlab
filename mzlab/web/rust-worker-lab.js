// @ts-strict
// The operations of rust-worker.js on the methods (.dam, Waters .EXP, Shimadzu .lcm) and on how an item was acquired: method, analog traces, PDA, delay, gradient.
// These files live in OPFS with the mzML; the lazy .wasm `filemethod` holds them parsed (`Labs`), loaded again (oldest first) whenever the set in OPFS changes, and is fetched
// only when there is a method: without one the engine answers.
import { createMetodoOps, methodModule } from "./rust-metodo.js";
import { loadModulo } from "./carica-modulo.js";
import { dadPurity, dadSubtract, dadUv } from "./rust-dad.js";
import { peptidePanel } from "./rust-peptide-panel.js";

export function createLabOps({ engine, ARCH, fileOf, lrOpen, slotOf, readerFor, jerr }) {
  let sig = null, n = 0;
  /** @type {any} the loaded methods (`Labs` of the module `filemethod`), null while there is none */ let labs = null;
  const KEPT = /\.(dam|exp|lcm)$/i;      // the methods kept in OPFS
  // name -> order of upload in this session: the files of the same millisecond keep it
  const seq = new Map();
  // Thermo `.meth` methods of this session: name -> { doc: the method/1 document the thermo module read from the file, size }; not kept in OPFS (the file is read once, at the load)
  const meths = new Map(), enc = new TextEncoder();
  // one at a time: the worker serves requests side by side, and a second pass that empties the list while the first fills it left a list with methods missing
  let last = Promise.resolve();
  const sync = () => { const p = last.then(reload); last = p.catch(() => {}); return p; };
  async function reload() {
    const list = (await ARCH.list("files", (/** @type {string} */ n) => KEPT.test(n) && !/\.part$/.test(n))).sort((a, b) => a.lastModified - b.lastModified || (seq.get(a.name) || 0) - (seq.get(b.name) || 0) || (a.name < b.name ? -1 : 1));
    const now = list.map(e => `${e.name}:${e.size}:${e.lastModified}`).join("|") + "#" + [...meths.keys()].join("|");
    if (now === sig) return;
    for (const x of list) if (/\.(exp|lcm)$/i.test(x.name)) ARCH.release(x.name);      // the upload leaves its handle open (lrPut lets go of a .dam itself)
    const next = list.length || meths.size ? new (await methodModule()).Labs() : null;
    for (const x of list) { const f = await ARCH.get("files", x.name); if (f) next.put(x.name, new Uint8Array(await f.arrayBuffer())); }
    for (const [name, x] of meths) next.put_doc(name, enc.encode(x.doc), x.size);       // after the .dam files: the order of the list is the order of the loads
    labs?.free(); labs = next; sig = now;
  }
  // the mzML of an item (name or name#tag) with its index open
  async function open(m) {
    const name = String(m.name).split("#")[0], f = await fileOf(name);
    if (!(await lrOpen(name))) jerr("err.engine.index", { name });
    await ARCH.lease("files", name);       // the method and the other per-item ops read the header of hundreds of scans: ~1 ms each from a File, ~10 us from a SyncAccessHandle (a File read where the handle is taken)
    return { slot: slotOf(name), f, rd: readerFor(f, ["files", name]) };
  }
  const metodoOp = createMetodoOps({ engine, ARCH, readerFor, open, sync, labs: () => labs });
  const listed = () => ({ info: labs ? labs.list() : "[]" });
  return async function labOp(m) {
    const mo = await metodoOp(m);
    if (mo) return mo;
    if (m.op === "lr_put" && KEPT.test(m.name)) seq.set(m.name, ++n);
    const e = engine();
    switch (m.op) {
      case "lr_meth_put": {      // a Thermo .meth (m.blob) loaded as a method: the thermo module reads its method/1 document, compared with the open files like a .dam
        const w = await loadModulo("thermo"), f = m.blob, rd = readerFor(f);
        let doc;
        try { const h = w.open([m.name], [f.size], (/** @type {number} */ _i, /** @type {number} */ o, /** @type {number} */ n) => rd(o, n)); try { doc = w.method(h, 0); } finally { w.close(h); } } catch (x) { jerr("err.file.notMeth", { name: m.name }); }
        meths.set(m.name, { doc, size: f.size }); sig = null; await sync(); return listed();
      }
      case "lr_meth_remove": meths.delete(m.name); sig = null; await sync(); return listed();
      case "lr_dam_sync": await sync(); return listed();
      case "lr_grad_make": return { info: (await methodModule()).gradient_make(m.fmt, m.text) };
      case "lr_method_warnings": await sync(); return { info: labs ? labs.warnings(JSON.stringify(m.have || [])) : '{"warnings":[]}' };
      case "lr_method": { await sync(); const o = await open(m), d = e.item_method(o.slot, m.name, o.f.size, o.rd); return { info: labs ? labs.method(d, m.name) : d }; }
      case "lr_gradient": { await sync(); const o = await open(m); return { info: labs ? labs.gradient(e.item_method(o.slot, m.name, o.f.size, o.rd), m.name) : "null" }; }
      case "lr_analog": { const o = await open(m); return { info: e.item_analog(o.slot, o.f.size, o.rd, m.i, m.n) }; }
      case "lr_pda": { const o = await open(m); return { info: e.item_pda(o.slot, o.f.size, o.rd) }; }
      case "lr_pda_map": { const o = await open(m); return { info: e.item_pda_map(o.slot, o.f.size, o.rd) }; }
      case "lr_pda_wavelength": { const o = await open(m); return { info: e.item_pda_wavelength(o.slot, o.f.size, o.rd, m.nm0, m.nm1) }; }
      case "lr_pda_spectrum": { const o = await open(m); return { info: e.item_pda_spectrum(o.slot, o.f.size, o.rd, m.rt0, m.rt1) }; }
      case "lr_pda_sub": { const o = await open(m), r = await open({ name: m.ref }); return { info: await dadSubtract(e.item_pda_matrix(o.slot, o.f.size, o.rd), e.item_pda_matrix(r.slot, r.f.size, r.rd), m) }; }
      case "lr_pda_uv": {
        const o = await open(m), b = m.blank ? await open({ name: m.blank }) : null, delay = m.delay == null ? NaN : m.delay;
        const ans = Number.isFinite(delay) ? "" : e.item_pda_delay(o.slot, m.name, o.f.size, o.rd);
        return { info: await dadUv(e.item_pda_matrix(o.slot, o.f.size, o.rd), b ? e.item_pda_matrix(b.slot, b.f.size, b.rd) : new Uint8Array(0), m.query, delay, ans) };
      }
      case "lr_pda_purity": { const o = await open(m); return { info: await dadPurity(e.item_pda_matrix(o.slot, o.f.size, o.rd), m) }; }
      case "lr_pda_propose": { const o = await open(m); return { info: e.item_pda_propose(o.slot, o.f.size, o.rd, m.rt0, m.rt1) }; }
      case "lr_peptide_panel": return { info: await peptidePanel(m.body || "", e, open) };
      case "lr_delay": { const o = await open(m); return { info: e.item_delay(o.slot, m.name, o.f.size, o.rd) }; }
    }
    return undefined;
  };
}
