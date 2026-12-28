// @ts-nocheck
// Carry-over of the card «Integrations»: for each integrated window, how much is left in the blanks injected after a loaded file, in a dialog.
// The order is the one of the start times of the files; when a file has none, the order of the list, and the dialog says which. The roles are those of the sample table (SAMPLES_DOC); the numbers are the Rust's (POST api/samples/carryover,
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
const num = v => v == null ? "" : String(v);

/** The rows of one table (the transitions or the traces), with the CSV the download gets. */
async function one(samples, table) {
  const [j, csv] = await Promise.all([post({ samples, table }), post({ samples, table, format: "csv" })]);
  const v = JSON.parse(j);
  if (v.error_key || !Array.isArray(v.rows)) throw new Error(v.error_key || "carryover");
  return { rows: v.rows, csv, duplicates: v.duplicates, known: v.order_source !== "unknown" };
}

/** `doc` with the start time of each file and no place in the run (the engine numbers the files by the times), or null when a file does not say it. */
async function timed(doc, files) {
  if (!G.COLS) await G.loadScript("columns-samples.js");
  const starts = await Promise.all(files.map(f => G.COLS.started(fileBase(f.file))));
  return starts.every(Boolean) ? { ...doc, samples: doc.samples.map((s, i) => ({ ...s, acquired: starts[i], injection_order: 0 })) } : null;
}

/** Why a row has no percent (the `reason` of carryover/1; literal keys: tools/controlla_i18n.py reads them). */
const WHY = () => ({ no_previous: t("carry.why.no_previous"), not_in_table: t("carry.why.not_in_table"), previous_absent: t("carry.why.previous_absent"),
  previous_zero: t("carry.why.previous_zero"), blank_absent: t("carry.why.blank_absent") });

function html(rows) {
  const W = WHY(), why = r => r.reason === "measured" ? num(r.carryover_pct) : h`<span title="${W[r.reason] || r.reason}">–</span>`;
  const trs = rows.map(r => h`<tr><th scope="row">${r.id}</th><td>${r.blank}</td><td class="num">${String(r.position)}</td><td>${r.previous || ""}</td><td class="num">${num(r.previous_area)}</td><td class="num">${num(r.blank_area)}</td><td class="num" data-pct>${raw(why(r))}</td></tr>`).join("");
  return h`<table class="qq-tab carry-tab"><thead><tr><th scope="col">${t("carry.h.ion")}</th><th scope="col">${t("carry.h.blank")}</th><th scope="col" title="${t("carry.h.pos.tip")}">${t("carry.h.pos")}</th><th scope="col">${t("carry.h.prev")}</th><th scope="col">${t("carry.h.prevArea")}</th><th scope="col">${t("carry.h.blankArea")}</th><th scope="col" title="${t("carry.h.pct.tip")}">${t("carry.h.pct")}</th></tr></thead><tbody>${raw(trs)}</tbody></table>`;
}

/** Opens the dialog for the CSV texts of the card (`tables`: the engine's tables, empty ones left out). */
async function open(tables) {
  const mine = ++generation;
  const samples = SAMPLES_DOC.doc(live()), ask = doc => Promise.all(tables.filter(Boolean).map(x => one(doc, x)));
  let parts, byTime = false;
  try {
    const run = await timed(samples, live());
    parts = run && await ask(run); byTime = !!parts && parts.every(p => p.known);
    if (!byTime) parts = await ask(samples);
  }
  catch (e) { if (mine !== generation) return; if (G.toast) G.toast(t("carry.fail")); console.warn(e); return; }
  if (mine !== generation || JSON.stringify(samples) !== JSON.stringify(SAMPLES_DOC.doc(live()))) return;
  const rows = parts.flatMap(p => p.rows), csv = parts.map((p, i) => i ? p.csv.split("\n").slice(1).join("\n") : p.csv).join("");
  const warning = parts.some(p => p.duplicates) ? h`<p role="status">${t("carry.duplicates")}</p>` : "";
  let d = document.getElementById("carry-dlg");
  if (!d) { d = document.createElement("dialog"); d.id = "carry-dlg"; d.className = "carry-dlg"; d.setAttribute("aria-labelledby", "carry-h"); document.body.append(d); }
  d.innerHTML = h`<h3 id="carry-h" title="${t("carry.note")}">${t("carry.title")}</h3><p data-carry-order>${byTime ? t("carry.order.time") : t("carry.order.list")}</p>${raw(warning)}<div class="qq-scroll">${raw(rows.length ? html(rows) : h`<p>${t("carry.none")}</p>`)}</div><div class="carry-act"><button type="button" class="manint-ic" data-carry-dl aria-label="${t("carry.csv")}" title="${t("carry.csv")}">CSV</button></div>`;
  d.querySelector("[data-carry-dl]").addEventListener("click", () => G.dl("carryover.csv", csv, "text/csv", { table: "carryover" }));
  if (!d.open) d.showModal();
}

G.CARRYOVER = { open };
