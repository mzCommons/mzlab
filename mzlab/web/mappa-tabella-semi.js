// @ts-check
// «Semi-quantitative estimate» of the feature-table panel (module, loaded with the panel): a short field for the user's standards (one line `row,concentration`),
// a unit label, and the step quant.semi_estimate added to the plan Flow runs. Nothing is computed here: the estimates are the CSV of that step (the same bytes as
// `mzlab-cli quant semi`); the page shows them with their 90 % interval, never as a calibrated value, and exports the CSV or copies it.
const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ o = {}) => I18N.t(k, o);
const NAME = "standards.csv";
const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
/** the lines `row,conc` (comma, semicolon, tab or space; `=` too) as the CSV the step reads, or the line that is wrong */
export function parseStandards(/** @type {string} */ text) {
  /** @type {string[]} */ const rows = []; let bad = 0;
  text.split(/\r?\n/).forEach((line, i) => {
    const s = line.trim(); if (!s || bad) return;
    const m = s.split(/[\s,;=]+/);
    if (m.length !== 2 || !/^\d+$/.test(m[0]) || !(Number(m[1]) > 0) || !Number.isFinite(Number(m[1]))) { bad = i + 1; return; }
    rows.push(`${m[0]},${m[1]}`);
  });
  return bad ? { bad, csv: "" } : { bad: 0, csv: rows.length ? "id,conc\n" + rows.join("\n") + "\n" : "" };
}
const cells = (/** @type {string} */ line) => line.split(",");
/** the fields of the estimate CSV the table shows */
/** [column of the CSV, title key, hint key]; literal keys, the i18n check finds them */
const SHOWK = [["id", "mapsq.col.id", "mapsq.col.id.title"], ["mz", "mapsq.col.mz", "mapsq.col.mz.title"], ["rt_min", "mapsq.col.rt", "mapsq.col.rt.title"], ["area", "mapsq.col.area", "mapsq.col.area.title"],
  ["conc_estimate", "mapsq.col.est", "mapsq.col.est.title"], ["conc_estimate_low", "mapsq.col.lo", "mapsq.col.lo.title"],
  ["conc_estimate_high", "mapsq.col.hi", "mapsq.col.hi.title"], ["conc_estimate_factor", "mapsq.col.fac", "mapsq.col.fac.title"],
  ["conc_estimate_domain", "mapsq.col.dom", "mapsq.col.dom.title"]];
const SHOW = SHOWK.map(k => k[0]);

/** the section under the parameters: `z` is the state of the panel, `go` runs the plan again */
export function mount(/** @type {any} */ p, /** @type {any} */ z, /** @type {() => Promise<void>} */ go) {
  const host = z.box.querySelector(".mzft-q"); if (!host) return;
  z.semiMod = { after };
  const s = z.semi || (z.semi = { text: "", unit: "ng/mL", csv: "" });
  const html = `<details${s.open || s.text ? " open" : ""}><summary>${T("mapsq.title")}</summary><p class="mzft-d">${T("mapsq.intro")}</p>` +
    `<p><label>${T("mapsq.std")} <textarea data-sq="std" rows="3" cols="22" spellcheck="false" placeholder="${esc(T("mapsq.ph"))}">${esc(s.text)}</textarea></label> ` +
    `<label>${T("mapsq.unit")} <input data-sq="unit" maxlength="16" size="8" value="${esc(s.unit)}"></label> <button type="button" data-sq="run">${T("mapsq.run")}</button></p>` +
    `<p class="mzft-s" data-sq="say" role="status"></p><div data-sq="out"></div></details>`;
  host.innerHTML = h`${raw(html)}`;      // every piece is a lang/ text or esc()aped
  const q = (/** @type {string} */ k) => /** @type {any} */ (host.querySelector(`[data-sq="${k}"]`));
  host.querySelector("details").addEventListener("toggle", (/** @type {any} */ e) => { s.open = e.target.open; });
  q("std").oninput = (/** @type {any} */ e) => { s.text = e.target.value; };
  q("unit").oninput = (/** @type {any} */ e) => { s.unit = e.target.value; };
  q("run").onclick = async () => {
    const r = parseStandards(s.text), say = q("say");
    if (r.bad) { say.textContent = T("mapsq.err.line", { n: r.bad }); return; }
    if (r.csv.split("\n").length < 4) { say.textContent = T("mapsq.err.few"); return; }
    if (!/^[^,"\r\n]{1,16}$/.test(s.unit)) { say.textContent = T("mapsq.err.unit"); return; }
    s.csv = r.csv; say.textContent = "";
    s.sha = [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(r.csv)))].map(b => b.toString(16).padStart(2, "0")).join("");
    const { F, S } = z;
    if (!z.semiId) {
      const gap = F.findStep(S.plan, "features.gapfill"), inst = F.addStep(S.plan, S.reg, "quant.semi_estimate");
      inst.in.table = gap.id + ".table"; inst.in.standards = "file:" + NAME; z.semiId = inst.id;
    }
    F.findStep(S.plan, "quant.semi_estimate").params = { unit: s.unit };
    S.samplesJson = { ...(S.samplesJson || {}), [NAME]: s.csv };
    await go();
  };
  if (s.out) show(z, host.querySelector('[data-sq="out"]'), s.out);
}
/** after a run: the estimates of the step are shown (the files of the run by key) */
export function after(/** @type {any} */ z, /** @type {Map<string, any>} */ files) {
  const f = z.semiId && files.get(z.semiId), host = z.box.querySelector('[data-sq="out"]'); if (!f || !host) return;
  z.semi.out = f.text; show(z, host, f.text);
}
function show(/** @type {any} */ z, /** @type {Element} */ host, /** @type {string} */ csv) {
  const lines = csv.trim().split("\n"), head = cells(lines[0]), ix = SHOW.map(k => head.indexOf(k)), model = head.indexOf("conc_estimate_model");
  const unit = z.semi.unit, th = SHOWK.map(k => `<th scope="col" title="${esc(T(k[2]))}">${T(k[1])}</th>`).join("");
  const rows = lines.slice(1).map(l => { const c = cells(l); return `<tr>${ix.map((i, j) => {
    const v = c[i] ?? ""; return SHOW[j] === "conc_estimate_domain" ? `<td>${c[model] === "standard" ? T("mapsq.standard") : v === "outside" ? T("mapsq.outside") : ""}</td>` : `<td>${esc(v)}</td>`; }).join("")}</tr>`; }).join("");
  const html = `<p class="mzft-c">${T("mapsq.note", { unit: esc(unit) })}</p><p><button type="button" data-sq="csv">${T("mapsq.csv")}</button> <button type="button" data-sq="cp">${T("mapsq.cp")}</button></p>` +
    `<div class="mzt-sc"><table class="mzft-t"><caption>${T("mapsq.cap", { n: lines.length - 1, unit: esc(unit) })}</caption><thead><tr>${th}</tr></thead><tbody>${rows}</tbody></table></div>`;
  host.innerHTML = h`${raw(html)}`;
  host.querySelector('[data-sq="csv"]').addEventListener("click", () => { const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" })); a.download = "semi-quant-estimates.csv"; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 1000); });
  host.querySelector('[data-sq="cp"]').addEventListener("click", () => { navigator.clipboard?.writeText(csv.replace(/,/g, "\t")); });
}
