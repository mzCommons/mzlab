// @ts-check
// «File and instrument» tab of the bench information bar (banco.js, BODY.fil): the HTML of its sections on ONE grid (labels column of the same width in
// every section; «Scans by type» as a list: name and count on a line, the RT range small under it) and the helper of the MS level label (MS<sup>n</sup>),
// also used by the other tabs of the bar, and the list «All the parameters of the header» (paramsHtml: rows that wrap, rounded numbers, readable names).
// Loaded by banco.js on first use; the numbers come from /api/fileinfo and /api/scaninfo, nothing is computed here but the display.

const CSS = `:is(#hri-body,.hri-body) .fi-kv{display:grid;grid-template-columns:minmax(9ch,34%) minmax(0,1fr);gap:2px 8px;margin:0}
:is(#hri-body,.hri-body) .fi-kv dt{color:var(--muted);overflow-wrap:break-word}:is(#hri-body,.hri-body) .fi-kv dd{margin:0;overflow-wrap:anywhere;-webkit-user-select:text;user-select:text}
:is(#hri-body,.hri-body) .fi-nw{white-space:nowrap}:is(#hri-body,.hri-body) .fi-ph{text-decoration:underline dotted;text-underline-offset:2px}
:is(#hri-body,.hri-body) .fi-types{list-style:none;margin:0;padding:0}:is(#hri-body,.hri-body) .fi-types li{display:grid;grid-template-columns:minmax(6ch,1fr) auto;gap:0 8px;padding:2px 0;border-bottom:1px solid var(--line)}
:is(#hri-body,.hri-body) .fi-tn{min-width:0}:is(#hri-body,.hri-body) .fi-w{display:inline-block;max-width:100%;overflow-wrap:anywhere}:is(#hri-body,.hri-body) .fi-c{white-space:nowrap;text-align:right;min-width:6ch;font-variant-numeric:tabular-nums;font-weight:600}
:is(#hri-body,.hri-body) .fi-rt{grid-column:1/-1;white-space:nowrap;font-size:calc(11px*var(--tz,1));color:var(--muted);font-variant-numeric:tabular-nums}
:is(#hri-body,.hri-body) sup,.ms-lv sup{font-size:.75em;line-height:0}
:is(#hri-body,.hri-body) .hp{margin:0}:is(#hri-body,.hri-body) .hp-r{display:flex;flex-wrap:wrap;align-items:baseline;gap:0 12px;padding:2px 0;border-bottom:1px solid var(--line)}
:is(#hri-body,.hri-body) .hp dt{flex:1 1 auto;min-width:0;color:var(--muted);overflow-wrap:break-word}
:is(#hri-body,.hri-body) .hp dd{margin:0 0 0 auto;max-width:100%;text-align:right;white-space:nowrap;font-variant-numeric:tabular-nums;-webkit-user-select:text;user-select:text}
/* A number keeps its row only while the label keeps 10 ch; below that the value drops under the label, right-aligned. The label breaks at spaces, never inside a word. */
:is(#hri-body,.hri-body) .hp-n dt{flex:1 1 10ch;min-width:min(10ch,100%)}:is(#hri-body,.hri-body) .hp-n dd{flex:0 1 auto;white-space:normal;overflow-wrap:break-word}
:is(#hri-body,.hri-body) .hp dd.hp-t{white-space:normal;overflow-wrap:anywhere}:is(#hri-body,.hri-body) .hp dd.hp-l{text-align:left}`;

/** @param {unknown} s */
const esc = s => EH(String(s ?? ""));
/** @param {unknown} v @param {number} d */
const fix = (v, d) => (v == null || !Number.isFinite(+v) ? "" : (+v).toFixed(d));
/** First letter of a name in capitals when it is all lowercase («orbitrap» → «Orbitrap»); acronyms such as FTMS stay as the file says them. @param {string} s */
const cap = s => s.replace(/^[a-zà-ÿ]/, c => c.toUpperCase());

/** The MS level as HTML: MS<sup>n</sup> (copied as plain «MSn»). @param {number | string} l */
export const msLv = l => `<span class="ms-lv">MS<sup>${esc(l)}</sup></span>`;

/** One section: heading and rows [label, value as HTML]; rows with no value are left out, and a section with no rows is not drawn.
 *  @param {string} title @param {[string, string][]} rows */
function section(title, rows) {
  const r = rows.filter(x => x[1] !== "");
  return r.length ? `<h2>${esc(title)}</h2><dl class="fi-kv">${r.map(([a, v]) => `<dt>${esc(a)}</dt><dd>${v}</dd>`).join("")}</dl>` : "";
}

/** @param {string[] | undefined} a @param {(s: string) => string} f */
const list = (a, f) => (a || []).filter(Boolean).map(f).join(", ");
const PLACEHOLDER = /custom unreleased software tool/i;

/** The body of the tab. @param {any} j answer of /api/fileinfo @param {any} [origin] `origin` of method/1: adds the original location */
export function fileHtml(j, origin = null) {
  const t = I18N.t, lv = Object.keys(j.levels || {}).sort((a, b) => +a - +b);
  const range = (/** @type {number[]} */ r) => (r && r[0] != null ? `${fix(r[0], 2)} – ${fix(r[1], 2)}` : "");
  const mz = lv.filter(l => j.mz_range && j.mz_range[l]).map(l => `<span class="fi-nw">${msLv(l)}: ${range(j.mz_range[l])}</span>`).join(" · ");
  const scans = lv.length ? `${esc(j.scans)} (${lv.map(l => `<span class="fi-nw">${msLv(l)}: ${esc(j.levels[l])}</span>`).join(", ")})` : esc(j.scans);
  const sw = list(j.software, s => (PLACEHOLDER.test(s) ? `<span class="fi-ph" title="${esc(t("bn.f.placeholder"))}">${esc(s)}</span>` : esc(s)));
  const types = (j.filters || []).map((/** @type {any} */ g) => `<li><span class="fi-tn">${String(g.key).split(/\s+/).map(w => `<span class="fi-w">${esc(w)}</span>`).join(" ")}</span><span class="fi-c">${esc(g.n)}</span>`
    + `<span class="fi-rt">${g.rt0 == null ? "" : esc(t("bn.f.rtType", { a: fix(g.rt0, 2), b: fix(g.rt1, 2) }))}</span></li>`).join("");
  return section(t("side.file"), [[t("lib.col.name"), esc(j.file)], [t("bn.f.date"), esc(j.start || t("bn.f.noDate"))], ...(origin ? METODO_ORIGIN.items(origin, "path") : []), [t("bn.f.rtRange"), range(j.rt) || (j.scans ? esc(t("warn.file.noTimes")) : "")], [t("bn.f.mzRange"), mz], [t("lib.all.scans"), scans]])
    + section(t("bn.f.instrument"), [[t("bn.f.model"), esc(cap(j.instrument || ""))], [t("bn.f.serial"), esc(j.serial || "")], [t("bn.f.analyzers"), list(j.analyzers, s => esc(cap(s)))], [t("bn.f.components"), list(j.components, s => esc(cap(s)))]])
    + section(t("bn.f.software"), [["Software", sw], [t("bn.f.source"), list(j.source_files, esc)], [t("bn.f.conversion"), list(j.conversion, esc)]])
    + (types ? `<h2>${esc(t("bn.f.byType"))}</h2><ul class="fi-types">${types}</ul>` : "");
}

// ---- «All the parameters of the header»: display only (the route, the CLI and scaninfo/1 keep the reader's names and digits; the tooltip has them)
/** @type {Record<string, string>} */
const UNIT = { millisecond: "ms", second: "s", minute: "min", microsecond: "µs", electronvolt: "eV", volt: "V", kilovolt: "kV", hertz: "Hz", dalton: "Da", "number of detector counts": "counts", "counts per second": "cps", percent: "%", "part per million": "ppm", "degree celsius": "°C", celsius: "°C" };
/** Acronyms of the reader's field names. @type {Record<string, string>} */
const ACRONYM = { agc: "AGC", ms: "MS", rf: "RF", tic: "TIC", rt: "RT", cv: "CV", faims: "FAIMS", hcd: "HCD", cid: "CID", etd: "ETD", dia: "DIA", sps: "SPS", ps: "PS", ovft: "OVFT", uv: "UV", ev: "eV", ppm: "ppm", mz: "m/z" };
const NUMBER = /^[-+]?(\d+(?:\.\d*)?|\.\d+)(e[-+]?\d+)?$/i;
const trimmed = (/** @type {number} */ x, /** @type {number} */ d) => String(+x.toFixed(d));

/** The readable name of a parameter and the unit its last word carries («opentfraw.max_ion_time_ms» → «Max ion time», ms).
 *  @param {string} raw @returns {{ text: string, unit: string }} */
function paramName(raw) {
  const w = raw.replace(/^opentfraw\./, "").replace(/^trailer\./, "").replace(/[_.:]+/g, " ").trim().split(/\s+/).filter(Boolean);
  let unit = "";
  const m = w.length > 1 ? /^\(?(ms|s|min|ppm|ev|%)\)?$/i.exec(w[w.length - 1]) : null;
  if (m) { w.pop(); unit = m[1].toLowerCase() === "ev" ? "eV" : m[1].toLowerCase(); }
  const text = w.map((x, i) => ACRONYM[x.toLowerCase()] || (i === 0 ? cap(x) : /^[A-Z][a-z]+$/.test(x) ? x.toLowerCase() : x)).join(" ");
  return { text: text || raw, unit };
}

/** The value as shown: a number with float noise rounded (the full text stays in `full`), the unit abbreviated, and whether the cell holds long text.
 *  @param {{ name: string, value: unknown, unit?: string }} p @param {string} nameUnit @returns {{ text: string, full: string, long: boolean, num: boolean }} */
function paramValue(p, nameUnit, label = "") {
  const raw = String(p.value ?? "").trim(), u0 = String(p.unit || "").trim();
  const full = raw + (u0 ? " " + u0 : "");
  // The label already ends with the unit («Base peak m/z»): the value does not repeat it.
  const inLabel = (/** @type {string} */ u) => !!u && label.toLowerCase().endsWith(" " + u.toLowerCase());
  if (!NUMBER.test(raw)) return { text: inLabel(u0) ? raw : full + (!u0 && nameUnit ? " " + nameUnit : ""), full, long: raw.length > 28, num: false };
  const x = +raw, [mant, exp] = raw.split(/e/i), dec = (mant.split(".")[1] || "").length;
  const unit = UNIT[u0.toLowerCase()] || u0 || nameUnit || (/temperature/i.test(p.name) ? "°C" : /s_lens_rf/i.test(p.name) ? "%" : "");
  let t = raw;
  if (exp !== undefined) { if (dec > 3) t = x.toExponential(3); }
  else if (dec > 4) t = unit === "m/z" || /(^|[^a-z])(mz|m\/z)|mass/i.test(p.name) ? trimmed(x, 4) : Math.abs(x) >= 1 ? trimmed(x, 2) : String(+x.toPrecision(3));
  else if (dec === 0 && Math.abs(x) >= 1000) t = x.toLocaleString("en-US");
  return { text: t + (unit && !inLabel(UNIT[unit.toLowerCase()] || unit) ? (unit === "%" ? "" : " ") + unit : ""), full, long: false, num: true };
}

/** The list of the header parameters of a scan: a row per parameter, the value on the same line when it fits and under the name when the panel is narrow;
 *  numbers never break. @param {{ name: string, value: unknown, unit?: string }[]} pairs */
export function paramsHtml(pairs) {
  return `<dl class="hp">${pairs.map(p => {
    const n = paramName(String(p.name)), v = paramValue(p, n.unit, n.text);
    return `<div class="hp-r${v.num ? " hp-n" : ""}"><dt${n.text !== p.name ? ` title="${esc(p.name)}"` : ""}>${esc(n.text)}</dt><dd${v.num ? "" : v.long ? ' class="hp-t hp-l"' : ' class="hp-t"'}${v.text !== v.full ? ` title="${esc(v.full)}"` : ""}>${esc(v.text)}</dd></div>`;
  }).join("")}</dl>`;
}

// ---- the «Header» tab: the main values of the scan, then all its parameters
/** @param {number | null | undefined} v @param {number} [d] */
const num = (v, d = 4) => (v == null || !Number.isFinite(+v) ? "" : String(+(+v).toFixed(d)));
// a value is text, or {h} for HTML built here (MS levels with their superscript)
/** @param {any[][]} rows */
const kv = rows => `<table>${rows.map(([a, b]) => `<tr><td class="muted">${esc(a)}</td><td class="v">${b && b.h != null ? b.h : esc(b)}</td></tr>`).join("")}</table>`;
/** The body of the header tab. @param {any} h answer of /api/scaninfo */
export function headHtml(h) {
  const top = [[I18N.t("bn.h.scan"), h.no], ["RT (min)", num(h.rt)], [I18N.t("bn.h.level"), { h: msLv(h.level) }], [I18N.t("lib.col.polarity"), h.polarity === "positive" || h.polarity === "negative" ? I18N.t(`bn.h.pol.${h.polarity}`) : h.polarity], [I18N.t("bn.h.filter"), h.filter], [I18N.t("bn.add.kind"), h.key], [I18N.t("bn.h.prec"), num(h.prec, 5)],
    [I18N.t("bn.h.isoWin"), h.iso ? `${num(h.iso[0])} – ${num(h.iso[1])}` : ""], [I18N.t("bn.h.act"), [h.act, h.ce != null ? I18N.t("bn.h.energy") + " " + num(h.ce, 2) : ""].filter(Boolean).join(" ")], [I18N.t("bn.h.res"), h.res ? Math.round(h.res) : ""],
    [I18N.t("bn.h.analyzer"), h.analyzer || ""], [I18N.t("bn.h.spectrum"), h.profile ? I18N.t("hr.mode.profile") : I18N.t("hr.mode.centroid")], ["TIC", h.tic != null ? (+h.tic).toExponential(3) : ""]].filter(x => x[1] !== "" && x[1] != null);
  return `<div class="row"><span class="muted">${I18N.t("bn.h.nParams", { n: h.pairs.length })}</span></div>` + kv(top) + `<h2>${I18N.t("bn.h.all")}</h2>` + paramsHtml(h.pairs);
}

if (!document.getElementById("fi-css")) { const st = document.createElement("style"); st.id = "fi-css"; st.textContent = CSS; document.head.appendChild(st); }
window.BFIL = { fileHtml, headHtml, msLv, paramsHtml };
