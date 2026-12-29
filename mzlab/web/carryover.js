// @ts-nocheck
// Carry-over of the card «Integrations»: for each integrated window, how much is left in the blanks injected after a loaded file, in a dialog.
// The list of the open files is not the order of the run, so no place is sent (0) and the engine pairs no blank: the dialog says it. The roles are those of the sample table (SAMPLES_DOC); the numbers are the Rust's (POST api/samples/carryover,
// mzlab_core::samples::carryover, the same bytes as `mzlab-cli quant carryover`). Loaded by integrazioni-manuali.js on the first click.
const G = window;
const t = (k, p = {}) => G.I18N.t(k, p);
const live = () => E.files.filter(f => f && !f.gone);
const post = body => fetch("api/samples/carryover", { method: "POST", body: JSON.stringify(body) }).then(r => {
  if (!r.ok) throw new Error("Carry-over HTTP " + r.status);
  return r.text();
});
let generation = 0;
document.addEventListener("samples", () => { generation++; });
/** The sample table of the open files with no place in the run. */
const unplaced = () => { const d = SAMPLES_DOC.doc(live()); return { ...d, samples: d.samples.map(s => ({ ...s, injection_order: 0 })) }; };
const num = v => v == null ? "" : String(v);

/** The rows of one table (the transitions or the traces), with the CSV the download gets. */
async function one(samples, table) {
  const [j, csv] = await Promise.all([post({ samples, table }), post({ samples, table, format: "csv" })]);
  const v = JSON.parse(j);
  if (v.error_key || !Array.isArray(v.rows)) throw new Error(v.error_key || "carryover");
  return { rows: v.rows, csv, duplicates: v.duplicates };
}

/** Why a row has no percent (the `reason` of carryover/1; literal keys: tools/controlla_i18n.py reads them). */
const WHY = () => ({ order_unknown: t("carry.order.unknown"), no_previous: t("carry.why.no_previous"), not_in_table: t("carry.why.not_in_table"), previous_absent: t("carry.why.previous_absent"),
  previous_zero: t("carry.why.previous_zero"), blank_absent: t("carry.why.blank_absent") });

function html(rows) {
  const W = WHY(), why = r => r.reason === "measured" ? num(r.carryover_pct) : h`<span title="${W[r.reason] || r.reason}">–</span>`;
  const trs = rows.map(r => h`<tr><th scope="row">${r.id}</th><td>${r.blank}</td><td class="num">${String(r.position)}</td><td>${r.previous || ""}</td><td class="num">${num(r.previous_area)}</td><td class="num">${num(r.blank_area)}</td><td class="num" data-pct>${raw(why(r))}</td></tr>`).join("");
  return h`<table class="qq-tab carry-tab"><thead><tr><th scope="col">${t("carry.h.ion")}</th><th scope="col">${t("carry.h.blank")}</th><th scope="col" title="${t("carry.h.pos.tip")}">${t("carry.h.pos")}</th><th scope="col">${t("carry.h.prev")}</th><th scope="col">${t("carry.h.prevArea")}</th><th scope="col">${t("carry.h.blankArea")}</th><th scope="col" title="${t("carry.h.pct.tip")}">${t("carry.h.pct")}</th></tr></thead><tbody>${raw(trs)}</tbody></table>`;
}

/** Opens the dialog for the CSV texts of the card (`tables`: the engine's tables, empty ones left out). */
async function open(tables) {
  const mine = ++generation;
  const samples = unplaced();
  let parts;
  try { parts = await Promise.all(tables.filter(Boolean).map(x => one(samples, x))); }
  catch (e) { if (mine !== generation) return; if (G.toast) G.toast(t("carry.fail")); console.warn(e); return; }
  if (mine !== generation || JSON.stringify(samples) !== JSON.stringify(unplaced())) return;
  const rows = parts.flatMap(p => p.rows), csv = parts.map((p, i) => i ? p.csv.split("\n").slice(1).join("\n") : p.csv).join("");
  const warning = parts.some(p => p.duplicates) ? h`<p role="status">${t("carry.duplicates")}</p>` : "";
  let d = document.getElementById("carry-dlg");
  if (!d) { d = document.createElement("dialog"); d.id = "carry-dlg"; d.className = "carry-dlg"; d.setAttribute("aria-labelledby", "carry-h"); document.body.append(d); }
  d.innerHTML = h`<h3 id="carry-h" title="${t("carry.note")}">${t("carry.title")}</h3><p data-carry-order>${t("carry.order.unknown")}</p>${raw(warning)}<div class="qq-scroll">${raw(rows.length ? html(rows) : h`<p>${t("carry.none")}</p>`)}</div><div class="carry-act"><button type="button" class="manint-ic" data-carry-dl aria-label="${t("carry.csv")}" title="${t("carry.csv")}">CSV</button></div>`;
  d.querySelector("[data-carry-dl]").addEventListener("click", () => G.dl("carryover.csv", csv, "text/csv", { table: "carryover" }));
  if (!d.open) d.showModal();
}

G.CARRYOVER = { open };
