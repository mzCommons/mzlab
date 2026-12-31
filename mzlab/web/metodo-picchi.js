// @ts-strict
// The peak table the program that wrote the file left in it (`method/1.vendor_peaks`, ANDI chromatography; docs/agenti/method.md): a section of its own in the Method window, never mixed
// with mzLab's integration. Only the columns that hold something; its warnings under the title. Lazy module (loadScript("m:metodo-picchi.js")); every text from a file goes through EH().

// the columns in the order they are drawn
const COLS = ["rt_min", "name", "amount", "amount_unit", "area", "area_percent", "height", "height_percent", "width_min", "start_min", "end_min", "baseline_start_min", "baseline_stop_min",
  "baseline_start_value", "baseline_stop_value", "start_code", "stop_code", "retention_index", "asymmetry", "efficiency", "manually_reintegrated"];
const isText = (/** @type {string} */ k) => k === "name" || k === "amount_unit" || k.endsWith("_code");

/** @param {any} d the method/1 document @param {(v: any) => string} shown the number rule of the window @param {(w: any) => string} line the sentence of a warning @param {(w: any) => boolean} mine the warnings of this table */
function html(d, shown, line, mine) {
  const t = d.vendor_peaks || {}, rows = t.rows || [], warn = (d.warnings || []).filter((/** @type {any} */ x) => x && x.key && mine(x));
  if (!rows.length && !warn.length) return "";
  // two decimals as everywhere in this window, but a small amount never reads as zero; a flag stays as written
  const cell = (/** @type {string} */ k, /** @type {any} */ v) => v == null ? "" : typeof v !== "number" || k === "manually_reintegrated" ? String(v) : v && Number(shown(v)) === 0 ? v.toPrecision(2) : shown(v);
  const cols = COLS.filter(k => rows.some((/** @type {any} */ r) => r[k] != null && r[k] !== ""));
  const head = (/** @type {string} */ k) => I18N.t(`method.doc.peaks.${k}`) + (k === "amount" && t.amount_unit ? ` (${t.amount_unit})` : "");
  const td = (/** @type {string} */ tag, /** @type {string} */ k, /** @type {number} */ i, /** @type {string} */ v) => {
    const css = (isText(k) ? "text-align:left;" : "") + (i ? "" : `position:sticky;left:0;background:var(--panel);${tag === "th" ? "z-index:1;" : ""}`);      // the first column stays in view
    return `<${tag}${tag === "th" ? ' scope="col"' : ""}${css ? ` style="${css}"` : ""}>${EH(v)}</${tag}>`;
  };
  const title = I18N.t("method.doc.peaks.title");
  const table = rows.length ? `<div class="tp-sc" role="region" tabindex="0" aria-label="${EH(title)}" style="max-height:40vh"><table><thead><tr>${cols.map((k, i) => td("th", k, i, head(k))).join("")}</tr></thead><tbody>${rows.map((/** @type {any} */ r) => `<tr>${cols.map((k, i) => td("td", k, i, cell(k, r[k]))).join("")}</tr>`).join("")}</tbody></table></div>` : "";
  return `<section class="msec" id="m-vpeaks"><h4 title="${EH(I18N.t("method.doc.peaks.tip"))}">${EH(title)}</h4>${t.name ? `<div class="sm muted">${EH(t.name)}</div>` : ""}${warn.map((/** @type {any} */ x) => `<div class="sm" role="note">${EH(line(x))}</div>`).join("")}${table}</section>`;
}

/** @type {any} */ (window).METODO_PEAKS = { html };
