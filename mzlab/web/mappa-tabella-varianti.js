// @ts-check
// «Variants» of the map's feature table panel (module, loaded on the first press): `mzlab-cli estimate --optimize` in the browser. The engine picks the
// subset of files and the grid around their measured values (`estimate_opt_plan` of the `hr` .wasm), each trial runs as a Flow plan (detect, align) with
// the «This browser» runner, the engine scores each aligned table and ranks them (`estimate_opt_parts`, `estimate_opt_render`: the CLI's bytes without
// its citation). In the app the native route `lr_estimate_opt` runs the CLI's trials in one call. Nothing is applied until the user presses «Use» on a row.
const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ o = {}) => I18N.t(k, o);
const G = /** @type {any} */ (window);
/** the steps a trial runs: the CLI's trial is detection and alignment only */
const KEEP = ["spectra.centroid", "index.mzidx", "features.detect", "features.align"];

/** the aggregate `estimate/1` of `names` as `mzlab-cli estimate` makes it: the per-file `estimates/1` of the `hr` .wasm, put together by `lr_estimate`
 * @param {any} pool @param {any} kit @param {string[]} names */
async function measured(pool, kit, names) {
  const idx = await kit.listIdx(), files = [];
  for (const name of names) {
    const f = idx.find((/** @type {any} */ i) => i.name === name + ".mzidx" || i.name === name.replace(/\.[^.]+$/, "") + ".mzidx");
    try {
      if (!f) throw { key: "err.engine.index", params: { name } };
      files.push(JSON.parse(await pool.ident("feat", "flow_estimate", { path: f.path, name, params: "{}" })));
    } catch (e) { const x = /** @type {any} */ (e) || {}; files.push({ file: name, error: { error_key: x.key || x.error_key || "err.file.unreadable", params: x.params || {} } }); }
  }
  return (await (await G.MZLAB_RUST_READY).rpc({ op: "lr_estimate", body: JSON.stringify({ files, plan: null }) })).info;
}

/** the plan of one trial: the base plan on the files of the subset, detection under the engine's preset with the trial's values, then alignment
 * @param {any} z @param {string[]} files @param {any} t @param {string} preset */
function trialPlan(z, files, t, preset) {
  const { F, S } = z, plan = F.basePlan(S.reg);
  plan.steps = plan.steps.filter((/** @type {any} */ i) => KEEP.includes(String(i.step).split("@")[0]));
  plan.inputs = files.map(name => ({ name, sha256: "", type: "mzml" }));
  const src = F.findStep(plan, "spectra.centroid"); if (src) src.in.source = files.map(n => "file:" + n);
  F.setPreset(F.findStep(plan, "features.detect"), preset);
  const set = (/** @type {string} */ id, /** @type {Record<string, any>} */ v) => { const inst = F.findStep(plan, id), step = S.reg.byId.get(id); for (const [k, x] of Object.entries(v)) F.setParam(inst, step, k, x, false); };
  set("features.detect", { floor: t.floor, min_height: t.min_height, min_points: t.min_points });
  if (t.ppm != null) set("features.align", { ppm: t.ppm });
  return { ...S, plan, history: [], future: [], problems: [] };
}

/** the ranked trials under the panel, each with «Use» @param {any} p @param {any} z @param {any} doc @param {() => void} redraw */
function show(p, z, doc, redraw) {
  const host = /** @type {HTMLElement} */ (z.box.querySelector(".mzft-v")), pc = (/** @type {number | null} */ x) => x == null ? "–" : (x * 100).toFixed(1);
  const head = [T("mapft.opt.col.rank"), T("mapft.opt.col.trial"), T("mapft.opt.col.rows"), T("mapft.opt.col.shape"), T("mapft.opt.col.iso"), T("mapft.opt.col.blank"), T("mapft.opt.col.cv"), T("mapft.opt.col.score")].map(k => h`<th scope="col">${k}</th>`).join("");
  const rows = doc.trials.map((/** @type {any} */ r, /** @type {number} */ i) => h`<tr><td>${r.rank}</td><td>${r.label}</td><td>${r.rows}</td><td>${pc(r.components.shape)}</td><td>${pc(r.components.iso)}</td><td>${pc(r.components.blank)}</td><td>${r.components.qc_cv == null ? "–" : r.components.qc_cv.toFixed(1)}</td><td>${r.score.toFixed(3)}</td><td><button type="button" data-use="${i}" title="${T("mapft.opt.use.tip")}">${T("mapft.opt.use")}</button></td></tr>`).join("");
  host.innerHTML = h`<table class="mzft-t"><caption>${T("mapft.opt.caption", { done: doc.done, planned: doc.planned, files: doc.subset.files.map((/** @type {any} */ f) => f.file).join(", ") })}</caption><thead><tr>${raw(head)}<th scope="col"><span class="sr-only">${T("mapft.opt.col.use")}</span></th></tr></thead><tbody>${raw(rows)}</tbody></table>`;
  host.querySelectorAll("[data-use]").forEach(b => b.addEventListener("click", () => {
    const t = doc.trials[+(/** @type {HTMLElement} */ (b).dataset.use || 0)].params, { F, S } = z;
    const set = (/** @type {string} */ id, /** @type {string} */ k, /** @type {any} */ v) => F.setParam(F.findStep(S.plan, id), S.reg.byId.get(id), k, v);
    set("features.detect", "floor", t.floor); set("features.detect", "min_height", t.min_height); set("features.detect", "min_points", t.min_points);
    if (t.ppm != null && !z.unit) set("features.align", "ppm", t.ppm);
    redraw(); /** @type {HTMLElement | null} */ (z.box.querySelector('[data-ft="opt"]'))?.focus();
  }));
  MAPPA.grow(p, "ft", Math.ceil(z.box.offsetHeight) + 4);
}

/** a press on «Variants»: every trial in order on the subset, then the ranked answer; «Cancel» stops between trials (the measured trial always runs)
 * @param {any} p @param {any} z @param {{ names: string[], busy: (on: boolean) => void, redraw: () => void }} c */
export async function variants(p, z, c) {
  if (z.busy) return;
  const { F } = z, web = F.runners.web, say = /** @type {HTMLElement} */ (z.box.querySelector(".mzft-s"));
  z.busy = true; z.cancelled = false; c.busy(true); z.opt = null;
  try {
    if (G.MZLAB_DESKTOP && F.desktopPost) {     // the app: the same trials by the native engine of the CLI in one call (`lr_estimate_opt`), the same bytes
      say.textContent = T("mapft.opt.measuring");
      const reply = await F.desktopPost("lr_estimate_opt", { names: c.names, files: 4 });
      if (z.cancelled) { say.textContent = T("mapft.opt.stopped"); return; }
      z.opt = reply;
      show(p, z, JSON.parse(z.opt), c.redraw); say.textContent = T("mapft.opt.done"); return;
    }
    const pool = await web.kit.getPool(), ask = (/** @type {string} */ op, /** @type {any} */ m) => pool.ident("feat", op, m);
    const first = JSON.parse(await ask("estimate_opt_plan", { names: JSON.stringify(c.names), n: 4, estimate: "" })), sub = first.files.map((/** @type {any} */ f) => f.file);
    say.textContent = T("mapft.opt.measuring");
    const estimate = await measured(pool, web.kit, sub);
    if (typeof estimate !== "string" || !estimate.startsWith("{")) throw new Error(T("mapft.opt.noEstimate"));
    const planText = await ask("estimate_opt_plan", { names: JSON.stringify(c.names), n: 4, estimate }), plan = JSON.parse(planText);
    const roles = JSON.stringify(plan.files.map((/** @type {any} */ f) => f.role)), parts = [];
    for (const [i, t] of plan.trials.entries()) {
      if (z.cancelled && parts.length) break;
      say.textContent = T("mapft.opt.trial", { n: i + 1, of: plan.trials.length, label: t.label });
      let res;
      try { res = await web.run(trialPlan(z, sub, t, plan.preset), { kind: "features" }); } catch (e) { if (z.cancelled && parts.length) break; throw e; }      // a trial cut by «Cancel» is left out
      if (!res || !res.table) throw new Error("no table");
      parts.push(JSON.parse(await ask("estimate_opt_parts", { table: res.table, roles })));
    }
    const stopped = parts.length < plan.trials.length;
    const reply = await ask("estimate_opt_render", { plan: planText, parts: JSON.stringify(parts), weights: "", stopped });     // the bytes of the answer, kept for the tests
    if (z.cancelled && !stopped) { say.textContent = T("mapft.opt.stopped"); return; }
    z.opt = reply;
    show(p, z, JSON.parse(z.opt), c.redraw);
    say.textContent = T(stopped ? "mapft.opt.stopped" : "mapft.opt.done");
  } catch (e) { say.textContent = T("mapft.err.run", { why: (F.message && F.message(/** @type {any} */ (e))) || String(e && /** @type {any} */ (e).message || e) }); }
  finally { z.busy = false; c.busy(false); MAPPA.grow(p, "ft", Math.ceil(z.box.offsetHeight) + 4); }
}
/** the panel was drawn again (a value changed, «Use»): the ranked trials stay under it @param {any} p @param {any} z @param {() => void} redraw */
export function again(p, z, redraw) { if (z.opt) show(p, z, JSON.parse(z.opt), redraw); }
