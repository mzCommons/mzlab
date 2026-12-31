// @ts-check
// Flow (administrator mode): quant.calibrate, quant.curve, quant.competition (`flow_competition`) and quant.kinetics in this browser (kinetics is `flow_kinetics_needed`, `flow_kinetics_fit` and `flow_kinetics` of the `flowcal` .wasm, the engine of `kinetics::kinetics_text`). Applying the imported calibration curves to the areas is `flow_quant` of the `flowcal` .wasm (`mzlab_ops::run::table::quant::quant_text`,
// the function `flow run` calls), so the concentrations CSV is the same bytes. The table is the alignment (or gap filling) of the same plan kept in OPFS, or the table a `table.filter` view of it
// stands for (`F.liveJobs.tableOf`); `curves` and `samples` are files of the plan (their text in S.samplesJson). quant.curve is `flow_curve` of the same module (`curve::curve_text`): its responses are a file of the plan or the
// text an earlier step of the plan kept (chrom.transitions), its standards too; both outputs (`<id>.json`, `<id>.csv`) are kept, the CSV also under `<id>.concentrations` for a later step wired to that port. The warnings go to the card of the step. The text is kept under the key of the job. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const STEPS = ["quant.calibrate", "quant.curve", "quant.kinetics", "quant.competition"];
  /** the words of the warnings of the step on its card (`ev.note` of flow-live.js), none when it has none @param {any} x @param {any} inst @param {string[] | undefined} w */
  const note = (x, inst, w) => { if (w && w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };
  const J = () => F.liveJobs, kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  /** an error of a .wasm ({error_key, params} as text) as the page's {key, params} @param {any} e */
  const asError = e => { let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ } return j && j.error_key ? Object.assign(new Error(j.error_key), { key: j.error_key, params: j.params || {} }) : e; };

  /** the text of a file of the plan on port `port` (null when the port is not wired, or the browser does not hold the file) @param {any} x @param {any} inst @param {string} port */
  const fileText = (x, inst, port) => {
    const ref = String(F.refs(inst, port)[0] || "");
    if (!ref.startsWith("file:")) return null;
    const t = x.S.samplesJson && x.S.samplesJson[ref.slice(5)];
    return typeof t === "string" ? t : null;
  };

  /** quant.calibrate @param {any} x @param {any} spec @param {any} inst */
  const run = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), samples = fileText(x, inst, "samples"), curves = fileText(x, inst, "curves");
    const tab = samples === null || curves === null ? null : await J().tableOf(x, p, inst, "table");
    if (!tab) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(samples) + "\n" + await J().sha(curves) + "\n" + tab.key), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); note(x, inst, hit.warnings); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      let made;
      try { made = JSON.parse(await p.ident("flowcal", "flow_quant", { params, table: await tab.read(), curves: enc(curves), samples: enc(samples) })); } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".csv", text: made.text }, warnings = made.warnings || [];
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, { ...r, warnings }); note(x, inst, warnings);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  /** the text on port `port`: a file of the plan, or the text an earlier step kept (null when neither is there) @param {any} x @param {any} inst @param {string} port */
  const portText = (x, inst, port) => {
    const ref = String(F.refs(inst, port)[0] || "");
    if (ref.startsWith("file:")) return fileText(x, inst, port);
    const up = ref ? x.files.get(ref) || x.files.get(ref.split(".")[0]) : null;   // a second output port is kept under `<id>.<port>`
    return up && typeof up.text === "string" ? up.text : null;
  };

  /** quant.curve @param {any} x @param {any} spec @param {any} inst */
  const curve = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), responses = portText(x, inst, "responses"), standards = portText(x, inst, "standards");
    if (responses === null || standards === null) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    // the job cache holds one {name, text} per key: the CSV is a second entry, `<key>-csv`, and a hit needs both
    const key = await J().sha(spec.key + "\n" + await J().sha(responses) + "\n" + await J().sha(standards)), hit = await J().recall(p, key, inst.id), hitCsv = hit && await J().recall(p, key + "-csv", inst.id);
    const keepBoth = async (/** @type {any} */ r) => { await F.webMsn.keep(r.name, r.text); await F.webMsn.keep(r.csvName, r.csv); x.files.set(inst.id, { id: inst.id, name: r.name, text: r.text }); x.files.set(inst.id + ".concentrations", { id: inst.id, name: r.csvName, text: r.csv }); };
    if (hit && hitCsv) { await keepBoth({ ...hit, csvName: hitCsv.name, csv: hitCsv.text }); note(x, inst, hit.warnings); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      let made;
      try { made = JSON.parse(await p.ident("flowcal", "flow_curve", { params, responses: enc(responses), standards: enc(standards) })); } catch (e) { throw asError(e); }
      const warnings = made.warnings || [], r = { name: inst.id + ".json", text: made.calibration, csvName: inst.id + ".csv", csv: made.concentrations, warnings };
      await keepBoth(r); await J().remember(p, key, r); await J().remember(p, key + "-csv", { name: r.csvName, text: r.csv }); note(x, inst, warnings);
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  /** the series of points of `flow_kinetics_needed` (each after the count of its numbers) in at most `parts` runs of about the same length @param {Float64Array} points @param {number} parts */
  const shares = (points, parts) => {
    const out = [];
    for (let from = 0, i = 0; i < points.length;) {
      i += 1 + points[i];
      if (i === points.length || i - from >= points.length / parts) { out.push(points.slice(from, i)); from = i; }
    }
    return out;
  };

  /** the answers of `fit(share, step)` for every share of `points`, a job of the pool each, in order; the step says how far they are @param {any} x @param {any} job @param {any} p @param {Float64Array} points @param {(share: Float64Array, step: (d: number, n: number) => void) => Promise<any>} fit */
  const inShares = (x, job, p, points, fit) => {
    const parts = shares(points, p.limit * 4), done = parts.map(() => 0);
    return Promise.all(parts.map((share, k) => fit(share, (d, n) => {
      done[k] = d / n; x.call("progress", { job, frac: done.reduce((a, b) => a + b, 0) / parts.length }).catch(() => {});
    }).then(r => { done[k] = 1; return r; })));
  };

  /** quant.kinetics: the points to fit, then their fits, each share a job of the pool, then the text; areas (the table of quant.targets), samples (a file of the plan) and the optional UV peaks, one JSON out under `<id>.json` @param {any} x @param {any} spec @param {any} inst */
  const kinetics = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), areas = portText(x, inst, "areas"), samples = fileText(x, inst, "samples");
    const wired = F.refs(inst, "uv").length > 0, uv = wired ? portText(x, inst, "uv") : "";
    if (areas === null || samples === null || uv === null) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(areas) + "\n" + await J().sha(samples) + "\n" + await J().sha(uv)), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text, warnings: hit.warnings }); note(x, inst, hit.warnings); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      let made;
      try {
        const ask = { params, areas: enc(areas), samples: enc(samples), uv: enc(uv) };
        const { points } = await p.ident("flowcal", "flow_kinetics_needed", ask, true);
        const fits = await inShares(x, j, p, points, (share, step) => p.ident("flowcal", "flow_kinetics_fit", { params, share }, false, step));
        made = JSON.parse(await p.ident("flowcal", "flow_kinetics", { ...ask, shares: fits }));
      } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".json", text: made.kinetics }, warnings = made.warnings || [];
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, { ...r, warnings }); note(x, inst, warnings);
      x.files.set(inst.id, { id: inst.id, ...r, warnings });
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  /** quant.competition: the runs table and the optional areas table (of quant.targets), one JSON out under `<id>.json` @param {any} x @param {any} spec @param {any} inst */
  const competition = async (x, spec, inst) => {
    const j = J().job(spec), p = await kit().getPool(), runs = portText(x, inst, "runs");
    const areas = F.refs(inst, "areas").length > 0 ? portText(x, inst, "areas") : "";
    if (runs === null || areas === null) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const key = await J().sha(spec.key + "\n" + await J().sha(runs) + "\n" + await J().sha(areas)), hit = await J().recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); note(x, inst, hit.warnings); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst), true), ...(inst.params || {}) });
    return J().detached(x, spec, inst, async () => {
      let made;
      try { made = JSON.parse(await p.ident("flowcal", "flow_competition", { params, runs: enc(runs), areas: enc(areas) })); } catch (e) { throw asError(e); }
      const r = { name: inst.id + ".json", text: made.competition }, warnings = made.warnings || [];
      await F.webMsn.keep(r.name, r.text); await J().remember(p, key, { ...r, warnings }); note(x, inst, warnings);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: warnings.length ? { ms: performance.now() - t0, warnings } : { ms: performance.now() - t0 } });
    });
  };

  F.webQuant = { competition, run, curve, kinetics, shares, inShares, STEPS };
})();
