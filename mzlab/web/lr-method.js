// @ts-strict
// The routes of lr.js about the methods (.dam) and how an item was acquired, answered by the Rust engine: /api/method, /api/method_warnings, /api/analog,
// /api/delay, /api/chrom?kind=pda, /api/gradient (GET and POST), /api/gradient_parse, POST /api/pdauv (the UV-Vis slot of a feature, feature-uv/1: `file` and `blank` are file names,
// `query` the table's answer (table_uv_query), `delay` minutes or null = the engine's estimate). `get` and `post` return { status, text }, or undefined when the route is
// not theirs, or null when it is not served (a part of a mixed file with a PDA for the delay, a reference file).
// The answers the Method window asks each time it opens. `method`: /api/method (a Thermo .raw reads hundreds of spectra for it) stays until the methods (.dam) change
// (clear) or the session's items do (a file opened again may have other bytes). `metodo`: method/1 is only shared while in flight (filemethod and metodo ask it together;
// a lone .wiff may give an open mzML its method later). A failed read is never kept.
import { createMeth } from "./lr-meth.js";

function keptAnswers(items, rpc) {
  const done = new Map(), flying = new Map();
  let seen = null;
  const hold = (map, key, make, keep) => {
    if (items() !== seen) { seen = items(); done.clear(); }
    let p = map.get(key);
    if (!p) { p = make(); map.set(key, p); p.then(() => { if (!keep) map.delete(key); }, () => { if (map.get(key) === p) map.delete(key); }); }
    return p;
  };
  return { method: name => hold(done, name, () => rpc({ op: "lr_method", name }), true), metodo: name => hold(flying, name, () => rpc({ op: "lr_metodo", name }), false), clear: () => done.clear() };
}

export function createMethodRoutes({ rpc, json, items }) {
  let methods = []; const gradients = new Map(), memo = keptAnswers(items, rpc);   // methods = App.methods(): [{name, size, info}], oldest first; gradients: item file -> the gradient typed, pasted or imported for it (the model)
  const api = { gradients, list: () => methods, clear: () => { methods = []; memo.clear(); } };
  const num = (q, k, d) => (q.get(k) === null || q.get(k) === "" ? d : Number(q.get(k)));
  // an error of the engine with a key: the JSON of Python's _fail (the page words it from the key); 500 for a GET, as Python's
  const fail = (e, status) => {
    let j = null; try { j = JSON.parse(e.raw); } catch (_) { /* not an engine error */ }
    if (!j || !j.error_key) throw e;
    if (j.error_key === "err.route.unavailable") return null;          // not served: the caller counts it as a miss
    return json({ error: j.error_key, error_key: j.error_key, params: j.params || {} }, status);
  };
  const item = q => { const k = num(q, "k", NaN), it = items(); return it && Number.isInteger(k) && it[k] ? it[k] : null; };
  const raw = r => ({ status: 200, text: r.info }), uvOp = b => ({ op: "lr_pda_uv", name: b.file, blank: b.blank || "", query: b.query, delay: Number.isFinite(b.delay) ? b.delay : null });

  Object.assign(api, createMeth({ rpc, json, list: () => methods, refresh: () => api.refresh() }));      // a Thermo .meth picked in «Load method» (lr-meth.js)

  api.refresh = async () => { memo.clear(); methods = JSON.parse((await rpc({ op: "lr_dam_sync" })).info); };

  api.get = async (path, q) => {
    if (path === "/api/method_warnings") {
      const its = items();
      if (!its || !methods.length) return json({ warnings: [] });      // no method loaded: nothing to compare (the page asks at every group of files that opens)
      return raw(await rpc({ op: "lr_method_warnings", have: [...new Set(its.map(x => x.kind))].sort() }));
    }
    if (!["/api/method", "/api/metodo", "/api/filemethod", "/api/analog", "/api/registro", "/api/delay", "/api/gradient", "/api/pdasub"].includes(path) && !(path === "/api/chrom" && q.get("kind") === "pda") && !(path === "/api/map" && q.get("kind") === "pda") && path !== "/api/uvspec" && path !== "/api/uvpropose" && path !== "/api/uvpurity") return undefined;
    const it = item(q), name = it && it.file;
    if (path === "/api/pdasub") {
      // file k minus the DAD of file `ref` (k of the other item); view = map | spectrum | trace, a/b = rt0/rt1 or nm0/nm1
      const rf = item(new URLSearchParams({ k: q.get("ref") || "" }));
      if (!it || !rf) return null;
      try {
        return raw(await rpc({ op: "lr_pda_sub", name, ref: rf.file, view: q.get("view") || "map", a: num(q, "a", NaN), b: num(q, "b", NaN), scale: q.get("scale") || "none", shift: num(q, "shift", 0), auto: q.get("auto") === "1" }));
      } catch (e) { return fail(e, 500); }
    }
    if (!it || q.get("ref")) return null;
    try {
      if (path === "/api/gradient") {
        if (!methods.length) return json({ gradient: gradients.get(name) || null });
        const g = JSON.parse((await rpc({ op: "lr_gradient", name })).info);
        return json({ gradient: g || gradients.get(name) || null });
      }
      if (path === "/api/method") return raw(await memo.method(name));
      // method/1 of the item (docs/agenti/method.md)
      if (path === "/api/metodo") return raw(await memo.metodo(name));
      // file_method/1 of the item (`mzlab-cli file method`): its method/1 and the precursors of its scans, in the lazy .wasm `filemethod`
      if (path === "/api/filemethod") {
        const m = JSON.parse((await memo.metodo(name)).info).method, base = name.split("#")[0];
        const its = (items() || []).filter(x => x.file.split("#")[0] === base).map(x => ({ info: { file: x.file, ms2_exps: x.ms2_exps || [] }, hr: !!x.hr }));
        return raw(await rpc({ op: "filemethod", sample: null, method: m ? JSON.stringify(m) : "", items: JSON.stringify({ schema: "items/1", items: its }) }));
      }
      if (path === "/api/analog") return raw(await rpc({ op: "lr_analog", name, i: num(q, "i", NaN), n: Math.max(10, Math.min(Math.trunc(num(q, "n", 2000)), 20000)) }));
      // a series of the instrument log of a .raw: {id, kind, unit, time, intensity}
      if (path === "/api/registro") return raw(await rpc({ op: "natregistro", name, serie: q.get("id") || "" }));
      // with mz0/mz1 the PDA trace is the one at that range of wavelengths (nm)
      if (path === "/api/chrom") return raw(await rpc(q.get("mz0") != null && q.get("mz1") != null ? { op: "lr_pda_wavelength", name, nm0: num(q, "mz0", NaN), nm1: num(q, "mz1", NaN) } : { op: "lr_pda", name }));
      if (path === "/api/map") return raw(await rpc({ op: "lr_pda_map", name }));
      if (path === "/api/uvspec") return raw(await rpc({ op: "lr_pda_spectrum", name, rt0: num(q, "rt0", NaN), rt1: num(q, "rt1", NaN) }));
      // the XWC band the engine proposes (at the strongest TWC peak, or in rt0..rt1)
      if (path === "/api/uvpropose") return raw(await rpc({ op: "lr_pda_propose", name, rt0: num(q, "rt0", NaN), rt1: num(q, "rt1", NaN) })); if (path === "/api/uvpurity") return raw(await rpc({ op: "lr_pda_purity", name, rt0: num(q, "rt0", NaN), rt1: num(q, "rt1", NaN), nm0: num(q, "nm0", NaN), nm1: num(q, "nm1", NaN), set: q.get("set") || "" }));      // UV peak purity (dad-purity/1), `set` = parameters as JSON
      // a part of a mixed file with a PDA reads its own scans: not served (null)
      return raw(await rpc({ op: "lr_delay", name }));
    } catch (e) { return fail(e, 500); }
  };

  const make = async (fmt, text) => JSON.parse((await rpc({ op: "lr_grad_make", fmt, text })).info);
  api.post = async (path, body) => {
    try {
      if (path === "/api/gradient_parse") return json({ gradient: await make(["course", "chromeleon"].includes(body.fmt) ? body.fmt : "csv", body.text || "") });
      if (path === "/api/pdauv") return raw(await rpc(uvOp(body)));
      if (path !== "/api/gradient") return undefined;
      const its = items();
      const ks = (Array.isArray(body.all) && body.all.length ? body.all : [body.k]).map(Number);
      if (!its || ks.some(k => !Number.isInteger(k) || !its[k])) return null;
      let model = null;
      if (body.text !== undefined && body.text !== null) model = await make(body.fmt === "chromeleon" ? "chromeleon" : "csv", body.text);
      else if (body.model) model = await make("model", JSON.stringify(body.model));
      for (const k of ks) { if (model) gradients.set(its[k].file, model); else gradients.delete(its[k].file); }
      return json({ gradient: model });
    } catch (e) { return fail(e, 400); }
  };
  return api;
}
