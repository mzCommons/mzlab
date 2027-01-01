// @ts-check
// «Feature table» of the 2D map (module, loaded on the first press of the button; the button exists only where the Tabui package is on, as the markers do).
// A panel under the map says what will run on the files open in Data (detect, align, gap fill: the plan Flow starts from), each value with where it comes from
// (typed here, measured by the engine for each file, or the default), lets the user change them, runs the plan with the «This browser» runner of Flow and opens the
// table under the map with the markers on; «Trends vs t0» adds the class step. Nothing is computed here: the plan, the recipe and the bytes are Flow's; the page names the command that makes the same table.
/** @typedef {{ rt: number, mz: number }} Pt */
const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ o = {}) => I18N.t(k, o);
const G = /** @type {any} */ (window);
/** what the panel shows: the step, then the parameters of it that matter for a table ([unit resolution, high resolution]); `measured` = the engine measures it for each file when the plan sets none */
const ROWS = [
  { step: "features.detect", params: [["floor", true], ["min_height", true], ["min_points", false]] },
  { step: "features.align", params: [["tol_da|ppm", false], ["rt_gap", false]] },
  { step: "features.gapfill", params: [["rt_tol", false]] },
];
const st = (/** @type {any} */ p) => MAPPA.st(p);
/** the input of the plan that holds the points marked on the map (a CSV target list: `features.union` takes it as a series) */
const MARKED = "marked.csv";

/** the panel of the map is shown or closed */
export async function toggle(/** @type {any} */ p) {
  const m = st(p); if (m.ft) { close(p); return; }
  m.ft = { busy: false, seq: 0 };
  const z = m.ft;
  const box = m.ft.box = document.createElement("div"); box.className = "mzft"; box.setAttribute("role", "region"); box.setAttribute("aria-label", T("mapft.region"));
  box.textContent = T("mapft.loading"); (m.exBox || m.tab || m.grid).after(box); MAPPA.grow(p, "ft", Math.ceil(box.offsetHeight) + 4);
  z.ready = boot(p, z).then(() => { if (m.ft === z) { draw(p); slot(p); } }).catch(e => {
    if (m.ft !== z) return;
    z.F = null; box.textContent = T("mapft.err.pkg"); console.error(e); MAPPA.grow(p, "ft", Math.ceil(box.offsetHeight) + 4);
  });
  await z.ready;
}
function close(/** @type {any} */ p) {
  const m = st(p), z = m.ft; if (!z) return; if (z.busy) cancel(z);
  z.box.remove(); m.ft = null; MAPPA.grow(p, "ft", 0); slot(p);
}
/** the offer «Trends vs t0» in the map options follows whether a plan is here to run */
const slot = (/** @type {any} */ p) => { const s = st(p); if (G.MAPFEAT && s.fslot && s.fslot.isConnected) G.MAPFEAT.controls(p, s.fslot); };
/** Flow's modules, the plan of the base and the state S that the runner needs (the plan and the registry; no Flow page) */
async function boot(/** @type {any} */ p, /** @type {any} */ z) {
  const Q = G.QTOOLS; if (!Q || !Q.flowBoot) throw new Error("no package");
  await Q.ensure(); const { F, lists } = await Q.flowBoot(Q.ctx); F.goLate(); await F.whenLate;
  // the button can be pressed while a large file is still loading: the parameters depend on the file of the map
  while (!p._a?.f) { if (st(p).ft !== z || !z.box.isConnected) return; await new Promise(done => setTimeout(done, 100)); }
  const reg = F.registry(lists), plan = F.basePlan(reg), unit = !(G.HR && HR.isHr(p._a.f, p._a.f.lv || 1));
  /** @type {any} */ const S = { plan, reg, problems: [], history: [], future: [], snap: "", cli: false, note: "" };
  if (unit) F.setPreset(F.findStep(plan, "features.detect"), "lr");        // the profile of unit resolution, as the Flow template of the unit-resolution table
  Object.assign(z, { F, S, unit });
}
/** the files the runner takes: those open in Data (their indexes in OPFS) */
const filesOf = (/** @type {any} */ p) => E.files.filter((/** @type {any} */ f) => (f.lv || 1) === (p._a.f.lv || 1)).map((/** @type {any} */ f) => f.label || f.file);

/** the plan reads the files open in Data by their names (the inputs `mzlab-cli flow run --in` looks for), as the Flow page names them */
function syncInputs(/** @type {any} */ p, /** @type {any} */ z) {
  const names = E.files.filter((/** @type {any} */ f) => (f.lv || 1) === (p._a.f.lv || 1)).map((/** @type {any} */ f) => f.file), plan = z.S.plan, src = z.F.findStep(plan, "spectra.centroid");
  plan.inputs = names.map((/** @type {string} */ name) => ({ name, sha256: "", type: "mzml" })); if (src) src.in.source = names.map((/** @type {string} */ n) => "file:" + n);
  const marked = z.S.samplesJson?.[MARKED];
  const dl = z.box.querySelector('[data-ft="marked"]');
  dl.hidden = !marked;
  dl.onclick = () => { if (z.checkMarks?.() === false) return; const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([marked], { type: "text/csv" })); a.download = MARKED; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000); };
  if (z.semi?.csv && z.semiId) plan.inputs.push({ name: "standards.csv", sha256: z.semi.sha, type: "report" });     // the standards typed in the semi-quantitative field
  if (marked) plan.inputs.push({ name: MARKED, sha256: z.markHash, type: "table" });       // the marked points (marked())
}
/** value, origin and the input of one parameter */
function cell(/** @type {any} */ z, /** @type {string} */ stepId, /** @type {string} */ spec, /** @type {boolean} */ measured) {
  const { F, S } = z, inst = F.findStep(S.plan, stepId), step = S.reg.byId.get(stepId), name = spec.split("|")[z.unit ? 0 : spec.includes("|") ? 1 : 0];
  const typed = !!(inst.params && inst.params[name] != null), def = F.defaults(inst, step)[name];
  return { name, inst, step, typed, value: typed ? inst.params[name] : def, origin: typed ? "typed" : measured ? "measured" : "default" };
}
function draw(/** @type {any} */ p) {
  const m = st(p), z = m.ft; if (!z || !z.F) return;
  const { F, S } = z, box = z.box, files = filesOf(p);
  const O = /** @type {Record<string, string>} */ ({ typed: T("mapft.o.typed"), measured: T("mapft.o.measured"), default: T("mapft.o.default") });
  const rows = ROWS.flatMap(r => r.params.map(([spec, measured]) => ({ r, c: cell(z, r.step, /** @type {string} */ (spec), /** @type {boolean} */ (measured)) })));
  const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const W = F.runners.web, web = !!(W.available && W.available()) || !!(/** @type {any} */ (window).MZLAB_DESKTOP && F.desktopPost);   // «Variants»: the browser runner, or the native route of the app
  const html = `<p class="mzft-f"><b>${T("mapft.files", { n: files.length })}</b> ${esc(files.join(", "))}</p>` +
    `<p class="mzft-f"><b>${T("mapft.profile")}</b> ${T(z.unit ? "mapft.profile.unit" : "mapft.profile.hr")}</p>` +
    `<table class="mzft-t"><caption>${T("mapft.params")}</caption><thead><tr><th scope="col">${T("mapft.col.step")}</th><th scope="col">${T("mapft.col.param")}</th><th scope="col">${T("mapft.col.value")}</th><th scope="col">${T("mapft.col.origin")}</th></tr></thead><tbody>` +
    rows.map(({ r, c }, i) => `<tr><th scope="row">${esc(F.nameOf(r.step)[0])}</th><td>${esc(c.name)}</td><td><input data-i="${i}" type="number" step="any" value="${esc(c.value)}" placeholder="${T("mapft.recipe")}" aria-label="${esc(c.name)}"></td><td data-o="${c.origin}">${O[c.origin]}</td></tr>`).join("") +
    `</tbody></table><p class="mzft-b"><button type="button" data-ft="run">${T("mapft.run")}</button> <button type="button" data-ft="cancel" disabled>${T("mapft.cancel")}</button> <button type="button" data-ft="opt"${web ? "" : " disabled"} title="${T(web ? "mapft.opt.tip" : "mapft.opt.off")}">${T("mapft.opt")}</button> <button type="button" data-ft="plan">${T("mapft.plan")}</button> <button type="button" data-ft="marked" hidden title="${T("mapft.marked.dl")}">${MARKED}</button> <button type="button" data-ft="off">${T("mapft.close")}</button></p>` +
    `<p class="mzft-s" role="status"></p><ul class="mzft-l"></ul><p class="mzft-c"><code>mzlab-cli flow run plan.mzflow.json --in FOLDER --out RUN</code> — ${T("mapft.cli")}</p><div class="mzft-q"></div><div class="mzft-v"></div><div class="mzft-h"></div>`;
  box.innerHTML = h`${raw(html)}`;   // every piece is a lang/ text or esc()aped
  box.querySelectorAll("input[data-i]").forEach((/** @type {any} */ e) => { const i = +e.dataset.i; e.addEventListener("change", () => { const { c } = rows[i], v = /** @type {HTMLInputElement} */ (e).value.trim(); F.setParam(c.inst, c.step, c.name, v === "" ? null : +v); draw(p); }); });
  const q = (/** @type {string} */ k) => /** @type {HTMLButtonElement} */ (box.querySelector(`[data-ft="${k}"]`));
  q("run").onclick = () => run(p); q("cancel").onclick = () => cancel(z); q("off").onclick = () => close(p);
  const busy = (/** @type {boolean} */ on) => { q("run").disabled = on; q("opt").disabled = on || !web; q("cancel").disabled = !on; };
  q("opt").onclick = () => import("./mappa-tabella-varianti.js").then(m => m.variants(p, z, { names: E.files.filter((/** @type {any} */ f) => (f.lv || 1) === (p._a.f.lv || 1)).map((/** @type {any} */ f) => f.file), busy, redraw: () => draw(p) }), console.error);
  if (z.opt) import("./mappa-tabella-varianti.js").then(m => m.again(p, z, () => draw(p)), console.error);
  import("./mappa-tabella-semi.js").then(m => m.mount(p, z, () => run(p)), console.error);
  syncInputs(p, z);
  q("plan").onclick = async () => { if (z.checkMarks?.() === false) return; const text = await (await import("./mappa-tabella-plan.js")).planText(F, S.plan), a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([text], { type: "application/json" })); a.download = "plan.mzflow.json"; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000); };
  MAPPA.grow(p, "ft", Math.ceil(box.offsetHeight) + 4);
}
/** a press on «Cancel»: every job of the live session that runs is stopped in the pool */
function cancel(/** @type {any} */ z) {
  const live = z.F.live && z.F.live.state && z.F.live.state(), pool = z.F.runners.web.kit.poolIfAny();
  z.cancelled = true; if (live && pool) for (const k of live.running.keys()) pool.cancelJob(k);
}
async function run(/** @type {any} */ p) {
  const z = st(p).ft, { F, S } = z, box = z.box, q = (/** @type {string} */ s) => /** @type {HTMLElement} */ (box.querySelector(s)), say = q(".mzft-s"), list = q(".mzft-l");
  if (z.busy || z.checkMarks?.() === false) return;
  if (z.markId) { box.querySelector(".mzft-m")?.remove(); delete z.marked; delete z.markedIds; }
  z.busy = true; z.cancelled = false; syncInputs(p, z); slot(p);
  const bt = /** @type {HTMLButtonElement} */ (q('[data-ft="run"]')), cn = /** @type {HTMLButtonElement} */ (q('[data-ft="cancel"]')); bt.disabled = true; cn.disabled = false;
  say.textContent = T("mapft.running"); list.textContent = "";
  const slots = new Map(S.plan.steps.map((/** @type {any} */ i) => { const li = document.createElement("li"); li.textContent = `${F.nameOf(String(i.step).split("@")[0])[0]} — ${T("mapft.waiting")}`; list.append(li); return [i.id, li]; }));
  const on = (/** @type {any} */ e) => { const ev = e.detail, li = slots.get(ev.passo); if (li) li.textContent = `${F.nameOf(String(S.plan.steps.find((/** @type {any} */ i) => i.id === ev.passo).step).split("@")[0])[0]} — ${F.webStepText(ev)}`; MAPPA.grow(p, "ft", Math.ceil(box.offsetHeight) + 4); };
  document.addEventListener("flow:web-step", on);
  try {
    const res = await F.runners.web.run(S, { kind: "features" });
    if (st(p).ft !== z || z.checkMarks?.() === false) return;
    if (!res || !res.table) throw new Error("no table");
    // the markers are turned on before the table is read: the table announces its rows to the map when it mounts
    MAPPA.prefs.feat = true; MAPPA.prefSave(); document.querySelectorAll('.pnl.map [data-mz="feat"]').forEach(b => { b.classList.add("on"); b.setAttribute("aria-pressed", "true"); });
    const files = res.filesByKey, kin = z.kinId && files.get(z.kinId + ".features"), bytes = kin ? await F.runners.web.kit.getPool().then((/** @type {any} */ pool) => pool.fs.read(F.liveJobs.DIR + kin.key + ".mzfeat")) : res.table;
    z.table = bytes;                                           // the bytes of the table shown, kept for the tests
    const item = /** @type {any} */ ({ type: "table", label: "feature-table.mzfeat", file: new File([bytes], "feature-table.mzfeat") }), host = q(".mzft-h"), prev = F.current;
    const comp = z.compId && files.get(z.compId); if (comp) item.companions = { label: comp.name, text: comp.text }; else if (z.unit) item.groupRun = () => groups(p);   // the rows of one RT
    host.textContent = ""; F.current = S;
    try { await F.viewFor("table", item).open(host, item); } finally { F.current = prev; }
    if (st(p).ft !== z || z.checkMarks?.() === false) return;
    if (z.markId) await showMarked(z, files);
    if (st(p).ft !== z || z.checkMarks?.() === false) return;
    if (!G.MAPFEAT) G.MAPFEAT = await import("./mappa-feat.js");      // the table announced its rows before the module was there: draw the markers now
    z.semiMod?.after(z, files);
    MAPPA.redraw(p); say.textContent = T("mapft.done");
  } catch (e) { say.textContent = z.cancelled ? T("mapft.cancelled") : T("mapft.err.run", { why: (F.message && F.message(/** @type {any} */ (e))) || String(e && /** @type {any} */ (e).message || e) }); }
  finally {
    document.removeEventListener("flow:web-step", on);
    z.busy = false; bt.disabled = false; cn.disabled = true;
    if (st(p).ft === z) { MAPPA.grow(p, "ft", Math.ceil(box.offsetHeight) + 4); slot(p); }
  }
}
/** «Trends vs t0» of the map options: the plan gets the step table.kinetic_class with its class columns on, and runs again (the steps already run are reused).
 * The samples port stays empty: the engine reads time 0 and the times from the file names, and says so when it cannot (err.kinclass.noTreated) */
export async function trends(/** @type {any} */ p) {
  const z = st(p).ft; if (!z || !z.F || z.busy || z.checkMarks?.() === false) return;
  const { F, S } = z;
  if (!z.kinId) { const inst = F.addStep(S.plan, S.reg, "table.kinetic_class"); delete inst.in.samples; inst.params = { ...(inst.params || {}), columns: "on" }; z.kinId = inst.id; }
  await run(p);
}
/** «Group by RT» of the table view (unit resolution): the plan gets features.companions on the gap-filled table and runs again; the view gathers the rows it links */
async function groups(/** @type {any} */ p) {
  const z = st(p).ft; if (!z || !z.F || z.busy || z.checkMarks?.() === false) return;
  const { F, S } = z;
  if (!z.compId) { const gap = F.findStep(S.plan, "features.gapfill"), c = F.addStep(S.plan, S.reg, "features.companions"); c.in.table = gap.id + ".table"; z.compId = c.id; }
  await run(p);
}
// Only declared polarities constrain the sweep. Keep the same sign in the downloaded CLI input.
function markedCsv(/** @type {any} */ p) {
  const pol = p._a.f.polarity, sign = pol === "positive" ? "+" : pol === "negative" ? "-" : "";
  const rows = MAPPA.pts(p).map((/** @type {Pt} */ q, /** @type {number} */ i) =>
    `M${i + 1},${+q.mz.toFixed(5)},${+q.rt.toFixed(4)}${sign ? "," + sign : ""}\n`);
  return rows.length ? "id,mz,rt" + (sign ? ",polarity" : "") + "\n" + rows.join("") : "";
}

/** «Rows» of the marked points: the points join the table of this map through features.union (origin on: a point on a detected row joins its target, never replaces it)
 * and quant.targets integrates every target in every file. `csv` is the target list of the points (id,mz,rt); the plan holds it as the input `marked.csv` */
export async function marked(/** @type {any} */ p) {
  const source = p._a?.f;
  // The detection table requires MS1 masses. PDA marks are wavelengths in nm.
  if (!source || p._a.pda || (source.lv || 1) !== 1) return;
  const csv = markedCsv(p), polarity = source.polarity;
  if (!csv) return;
  // HR widths scale with m/z. Snapshot the slope before awaiting the runner or digest.
  const slope = () => G.HR && HR.isHr(source, 1) ? HR.tolDa(source, 1, 1) : null;
  const initialSlope = slope();
  const valid = () => p._a?.f === source && !p._a.pda && (source.lv || 1) === 1 &&
    source.polarity === polarity && slope() === initialSlope && markedCsv(p) === csv;
  const opening = st(p).ft ? null : toggle(p);
  const z = st(p).ft; if (!z || z.busy) return;
  const ticket = z.markTicket = {};
  await (opening || z.ready);
  if (st(p).ft !== z || z.markTicket !== ticket || !z.F || z.busy) return;
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(csv));
  if (st(p).ft !== z || z.busy || z.markTicket !== ticket || !valid()) return;
  // Both Flow steps take one absolute half-window. Never shrink another ion's window or broaden a low-mass one.
  let da = 0.5;
  if (G.HR && HR.isHr(source, 1)) {
    const widths = new Set(csv.trim().split("\n").slice(1).map(row => HR.tolDa(source, Number(row.split(",")[1]), 1)));
    const width = widths.values().next().value;
    if (widths.size !== 1 || width == null || !(width >= 0.001 && width <= 5)) {
      z.box.querySelector(".mzft-s").textContent = T(widths.size > 1 ? "mapft.err.windows" : "mapft.err.window");
      MAPPA.grow(p, "ft", Math.ceil(z.box.offsetHeight) + 4);
      return;
    }
    da = width;
  }
  z.markHash = [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, "0")).join("");
  const { F, S } = z; S.samplesJson = { ...(S.samplesJson || {}), [MARKED]: csv };
  z.checkMarks = () => {
    const fresh = valid();
    if (!fresh) {
      z.box.querySelector(".mzft-m")?.remove(); delete z.marked; delete z.markedIds;
      z.box.querySelector(".mzft-s").textContent = T("mapft.err.stale");
    }
    return fresh;
  };
  const sign = polarity === "positive" ? "+" : polarity === "negative" ? "-" : "any";
  for (const step of ["features.detect", "features.estimate"]) {
    const inst = F.findStep(S.plan, step);
    if (inst) inst.params = { ...inst.params, polarity: sign === "+" ? 1 : sign === "-" ? -1 : 0 };
  }
  if (!z.markId) {
    const gap = F.findStep(S.plan, "features.gapfill"), u = F.addStep(S.plan, S.reg, "features.union");
    u.in.table = [gap.id + ".table", "file:" + MARKED];
    const q = F.addStep(S.plan, S.reg, "quant.targets"); q.in.targets = u.id + ".targets"; z.markId = q.id;
  }
  const quant = S.plan.steps.find((/** @type {any} */ step) => step.id === z.markId);
  const union = F.findStep(S.plan, "features.union");
  union.params = { ...(union.params || {}), origin: "on", da, polarity: sign };
  quant.params = { ...(quant.params || {}), ms_level: 1, da };
  await run(p);
}
/** the rows of the marked points under the table: from union/1, which target each point joined (with a table row or alone), and the quant.targets rows of those targets
 * (the whole list, every table row measured again, is the run's file and what the CLI writes) */
async function showMarked(/** @type {any} */ z, /** @type {Map<string, any>} */ files) {
  const f = files.get(z.markId), u = files.get(z.F.findStep(z.S.plan, "features.union").id + ".union"), host = z.box.querySelector(".mzft-h"); if (!f || !u || !host) throw new Error("Missing marked rows");
  /** @type {Map<string, string>} */ const at = new Map();          // target id -> «M1 (with a table row)» / «M2 (new)»
  for (const t of JSON.parse(u.text).targets || []) { const own = (t.members || []).filter((/** @type {any} */ r) => r.series === MARKED); if (own.length) at.set(t.id, own.map((/** @type {any} */ r) => r.id).join("+") + " → " + t.id + " (" + T(own.length < (t.members || []).length ? "mapft.marked.joined" : "mapft.marked.new") + ")"); }
  const box = document.createElement("div"); box.className = "mzft-m"; box.style.cssText = "max-height:260px;overflow:auto"; host.prepend(box);   // first, and long lists scroll inside
  const note = document.createElement("p"); note.className = "mzft-c"; note.textContent = [...at.values()].join(" · ");
  box.append(note); z.marked = f.text; z.markedIds = [...at.keys()];          // the bytes of the run and the targets of the points, kept for the tests
  const item = { type: "table", label: "marked-rows.csv", text: async () => {
    /** @type {string[][]} */ const rows = z.F.parseCsv(f.text);
    return rows.filter((row, i) => !i || at.has(row[1])).map(row => row.map(v => /[",\r\n]/.test(v) ? '"' + v.replace(/"/g, '""') + '"' : v).join(",")).join("\n") + "\n";
  } };
  await z.F.viewFor("table", item).open(box, item);
}
