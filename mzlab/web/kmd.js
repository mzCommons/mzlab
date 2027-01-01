// @ts-strict
"use strict";
// Kendrick mass defect (KMD) of the feature table (high resolution only; «Statistica» panel), for the PFAS and any other series of ions that differ by a whole
// number of repeating units (one of the list, any formula, or every unit of the list in turn). Calculated by the Rust engine (api/kmd). A VIEW and a list of CANDIDATE series with their evidence
// (members, steps, retention trend): the program never says what an ion is. Click on a point or a row: XIC of the ion and its profile in time.
const KMD_HELPERS = (() => {
  const t = (k, p) => I18N.t(k, p), eh = s => EH(s == null ? "" : s);
  const validPin = p => (p && Number.isFinite(+p.mz) && Number.isFinite(+p.km) && Number.isFinite(+p.kmd)
    ? { unit: String(p.unit || ""), mz: +p.mz, km: +p.km, kmd: +p.kmd } : null);
  const pinNote = (ap, unit) => (ap ? `<p id="kmd-pin-note" class="sm">${eh(t("kmd.pin.note", { mz: KMDVIEW.fmt(ap.mz, 4), km: KMDVIEW.fmt(ap.km, 4), kmd: KMDVIEW.fmt(ap.kmd, 4), unit }))} <button type="button" id="kmd-pin-clear" class="sec">${eh(t("kmd.pin.clear"))}</button></p>` : "");
  function xlsx(res) {
    const u = res.unit;
    dlx("kmd.xlsx", [{ name: "Features", head: ["ID", "m/z", "RT", "KM", "NKM", "KMD", t("kmd.col.series")], rows: res.rows.map(r => [r.id, r.mz, r.rt, r.km, r.nkm, r.kmd, r.series || ""]), widths: [10, 12, 8, 12, 8, 10, 8] },
      { name: "Series", head: [t("kmd.col.series"), t("kmd.col.members"), "KMD", t("kmd.col.span"), t("kmd.col.steps"), t("kmd.col.rt")], rows: res.series.map(s => [s.n, s.members.length, s.kmd, s.spanMDa, KMDVIEW.stepsText(s), s.rho == null ? "" : s.rho]), widths: [8, 10, 10, 12, 16, 12] },
      { name: "Parameters", head: [t("kmd.param"), t("kmd.value")], rows: [[t("kmd.unit"), u.id], [t("kmd.unit.mass"), u.mass], [t("kmd.tol"), res.tolMDa], [t("kmd.min"), res.minMembers], [t("kmd.charge"), res.charge || 1]], widths: [30, 14] }], { table: "kmd" });
  }
  const form = st => `<form id="kmd-form" class="qq-form"><label>${t("kmd.unit")} <span id="kmd-unit-at"></span></label>`
    + `<label>${t("kmd.tol")} <input id="kmd-tol" value="${st.tol}" data-num=">0" size="4"></label><label>${t("kmd.min")} <input id="kmd-min" value="${st.min}" data-num="2: i" size="3"></label>`
    + `<label title="${eh(t("kmd.charge.tip"))}">${t("kmd.charge")} <select id="kmd-z">${[1, 2, 3, 4].map(z => `<option${z === st.z ? " selected" : ""}>${z}</option>`).join("")}</select></label><button type="submit" id="kmd-go">${t("kmd.go")}</button></form>`;
  /** the field of the unit in the form: a list, or a formula */
  function unitField(box, unit) {
    const f = KMDCALC.field(unit, [["all", t("kmd.unit.all")]], { unit: t("kmd.unit"), formula: t("kmd.unit.formula"), other: t("kmd.unit.other") });
    f.select.id = "kmd-unit"; f.input.id = "kmd-formula"; f.input.setAttribute("aria-describedby", "kmd-msg");
    box.querySelector("#kmd-unit-at").replaceWith(f.box);
    return f;
  }
  /** the answer of the engine for the ions of the table */
  async function ask(tb, st) {
    const features = tb.features.map((f, i) => ({ id: f.id ?? i, mz: +f.mz, rt: f.rt == null ? null : +f.rt }));
    const resp = await fetch("api/kmd", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ features, unit: st.unit, tolMDa: st.tol, minMembers: st.min, charge: st.z }) });
    const j = await resp.json();
    if (j.error) throw (window.I18N && I18N.err ? I18N.err(j) : new Error(j.error));
    if (window.WORKFLOW && WORKFLOW.logOp) WORKFLOW.logOp("stat_kmd", { unit: st.unit, tol: st.tol, min: st.min, ...(st.z > 1 ? { charge: st.z } : {}), n: j.rows.length, series: (j.units || [j]).reduce((n, u) => n + u.series.length, 0) });
    return j;
  }
  /** the XIC of an ion and its profile in time */
  function openIon(r) {
    if (window.HR && typeof addPanel === "function") {
      const ht = HR.ionTrace(r.mz, { obs: false });
      if (ht) { const ex = E.panels.find(p => p.kmdIon); if (ex) { ex.traces = [ht]; if (typeof ctl === "function") ctl(ex); draw(ex); reveal(ex); } else { const np = addPanel("xic", { traces: [ht] }); np.kmdIon = true; reveal(np); } }
    }
    if (window.PROFILO && r.rt != null) PROFILO.show(r.mz, r.rt);
  }
  function onKeyDown(e) {
    if (e.key !== "Enter" && e.key !== " ") return;
    const el = e.target.closest?.("#kmd-tab tbody tr, #kmd-series tbody tr, #kmd-units tbody tr, #kmd-plot g[data-i]");
    if (!el) return;
    e.preventDefault();
    const series = el.closest("#kmd-series") && el.dataset.s;
    el.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    // Filtering replaces the series table, including the active row.
    if (series != null) e.currentTarget.querySelector(`#kmd-series tr[data-s="${series}"]`)?.focus();
  }
  return { validPin, pinNote, xlsx, form, unitField, ask, openIon, onKeyDown };
})();
const KMD = (() => {
  const KEY = NOMI.KEY("kmd"), t = (k, p) => I18N.t(k, p), eh = s => EH(s == null ? "" : s);
  const st = Object.assign({ unit: "CF2", tol: 3, min: 3, z: 1 }, lsObj(KEY));
  const save = () => { try { localStorage.setItem(KEY, JSON.stringify(st)); } catch (_) { /* no storage */ } };
  let res = null, all = null, field = null, selSer = null, selRow = null, curBox = null, pin = null, wantOpen = false;
  const activePin = () => (pin && res && (!pin.unit || pin.unit === res.unit.id) ? pin : null);
  const setUnit = id => { if (st.unit !== id) { st.unit = id; res = all = null; selSer = null; selRow = null; save(); } };
  const setPin = p => { pin = KMD_HELPERS.validPin(p); wantOpen = !!pin; if (curBox && curBox.isConnected && res) paintRes(curBox); };
  async function compute() {
    const tb = TABELLA.table;
    res = all = null;
    if (!tb) { selSer = null; selRow = null; return null; }
    const j = await KMD_HELPERS.ask(tb, st);
    if (j.units) all = j; else res = j;
    selSer = null; selRow = null;
    return res;
  }
  function paintRes(box) {
    const el = box.querySelector("#kmd-res");
    if (!el) return;
    if (!res) { el.innerHTML = all ? KMDVIEW.unitsTable(all) : ""; return; }
    const ap = activePin(), rest = KMD_HELPERS.pinNote(ap, res.unit.id) + `<p class="sm">${t("kmd.plot.note")}</p>`
      + `<h4 class="sm" style="margin:8px 0 2px">${t("kmd.series.title")}</h4>${KMDVIEW.seriesTable(res, selSer)}<p class="sm">${t("kmd.evidence")}</p>`
      + `<h4 class="sm" style="margin:8px 0 2px">${t("kmd.feat.title")}${selSer != null ? ` <button type="button" id="kmd-all" class="sec">${t("kmd.all")}</button>` : ""}</h4>${KMDVIEW.featTable(res, selSer, selRow)}`
      + `<div class="qq-form"><button type="button" id="kmd-xlsx">Excel</button></div>`;
    KMDCLOUD.paint(el, res, selSer, selRow, `<p class="sm" role="status">${eh(t("kmd.sum", { n: res.rows.length, s: res.series.length, k: res.rows.filter(r => r.series).length, unit: res.unit.id }))}</p>`, rest, ap);
  }
  function paint(box) {
    const tb = TABELLA.table;
    box.innerHTML = `${KMD_HELPERS.form(st)}${tb ? "" : `<p class="sm">${t("kmd.needtable")}</p>`}<div id="kmd-msg" class="sm bad" role="alert"></div><div id="kmd-res"></div>`;
    field = KMD_HELPERS.unitField(box, st.unit);
    if (tb && !res && !all) run(box); else paintRes(box);
  }
  /** computes and draws; an error is said under the form, and a text that is no unit marks its field */
  async function run(box) {
    const msg = box.querySelector("#kmd-msg"); if (msg) msg.textContent = "";
    try { await compute(); } catch (err_) {
      const err = /** @type {Lanciato} */ (err_); if (msg) msg.textContent = String(err && err.message || err);
      if (field && !field.input.hidden && /** @type {any} */ (err).key === "err.stat.kmd.unit") { field.input.setAttribute("aria-invalid", "true"); field.input.focus(); }
    }
    if (curBox === box && box.isConnected) paintRes(box);
  }
  /** from the table of all units to the plot of one, with the series picked */
  async function openUnit(box, unit, first) {
    st.unit = unit; save(); field.set(unit); await run(box);
    const s = res && res.series.find(x => x.members.includes(first));
    if (s) { selSer = s.n; paintRes(box); }
  }
  function selectRow(i, box) {
    selRow = i; const r = res && res.rows.find(x => x.i === i); if (!r) return;
    paintRes(box);
    KMD_HELPERS.openIon(r);
  }
  document.addEventListener("tabella", () => { res = all = null; selSer = null; selRow = null; if (curBox && curBox.isConnected) paint(curBox); });
  function mount(box) {
    const w = /** @type {any} */ (window), pend = w._kmdOpen;
    if (pend) { delete w._kmdOpen; if (pend.unit) setUnit(pend.unit); if (pend.pin) pin = KMD_HELPERS.validPin(pend.pin); wantOpen = true; }
    if (wantOpen) { wantOpen = false; const det = box.closest("details"); if (det && !det.open) det.open = true; }
    curBox = box; paint(box);
    box.onsubmit = async e => {
      e.preventDefault();
      const tol = numIt(box.querySelector("#kmd-tol").value), mn = parseInt(box.querySelector("#kmd-min").value, 10);
      st.unit = field.get(); st.tol = tol > 0 ? tol : 3; st.min = mn >= 2 ? mn : 3; st.z = +box.querySelector("#kmd-z").value; save();
      await run(box);
    };
    box.onclick = e => {
      if (e.target.id === "kmd-xlsx" && res) { KMD_HELPERS.xlsx(res); return; }
      if (e.target.id === "kmd-all") { selSer = null; paintRes(box); return; }
      if (e.target.id === "kmd-pin-clear") { pin = null; paintRes(box); return; }
      const ur = e.target.closest("#kmd-units tbody tr");
      if (ur) { openUnit(box, ur.dataset.unit, +ur.dataset.first); return; }
      const sr = e.target.closest("#kmd-series tbody tr");
      if (sr && res) { selSer = selSer === +sr.dataset.s ? null : +sr.dataset.s; paintRes(box); return; }
      const el = e.target.closest("#kmd-tab tbody tr, #kmd-plot g[data-i]");
      if (el && res) selectRow(+el.dataset.i, box);
    };
    KMDCLOUD.bind(box, () => res, i => selectRow(i, box), activePin);          // the dense plot: nearest ion on click and hover
    box.onkeydown = KMD_HELPERS.onKeyDown;
  }
  if (typeof STAT !== "undefined") STAT.add({ id: "kmd", title: "kmd.title", hr: true, visible: () => true, mount });
  return { mount, compute, setUnit: id => setUnit(id), setPin, plotTable: () => KMDVIEW.plotTable(res), selectRow, get result() { return res; }, get units() { return all; }, get params() { return st; }, get pin() { return pin; } };
})();
window.KMD = KMD;
