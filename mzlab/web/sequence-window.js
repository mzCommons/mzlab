// @ts-check
// The Sequence window: the rows of a Thermo sequence file (`.sld`) dropped on the page, as `sequence/1` gives them (docs/agenti/sequence.md, `mzlab-cli file sequence`). The bytes go
// to `api/sequence` in base64 (the lazy .wasm `sequence` in the browser, the native engine in the app: the same text either way). Nothing is filled in: a field the file does not
// hold stays empty. The raw file names are a hint only: a name that matches a file of the session is marked, nothing is opened or joined. Lazy (loadScript("m:sequence-window.js")).
const W = /** @type {any} */ (window);
/** a sequence file is a few kB; more than this is not one */
const MAX_BYTES = 64 << 20;
/** rows drawn at most: a long run list stays readable and the table cheap */
const MAX_ROWS = 2000;

const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
const cell = (/** @type {any} */ v) => (v == null || v === "" ? "" : EH(String(v)));
/** the name of a run without its folder and its extension, lower case: `C:\data\Std_1.raw` and `std_1` match */
const stem = runLabel;

/** the bytes of a file as base64, in pieces (a long argument list breaks fromCharCode) */
async function base64(/** @type {File} */ f) {
  const b = new Uint8Array(await f.arrayBuffer());
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, /** @type {any} */ (b.subarray(i, i + 0x8000)));
  return btoa(s);
}

/** the `sequence/1` document of a file, or with `run` where that run sits in it (`run_order/1`); an engine error is thrown with its message from the catalog */
async function read(/** @type {File} */ f, /** @type {any} */ run = null) {
  if (f.size > MAX_BYTES) throw new Error(t("seq.tooBig", { name: f.name }));
  const r = await fetch("api/sequence", { method: "POST", body: JSON.stringify({ name: f.name, data: await base64(f), run }) });
  const j = JSON.parse(await r.text());
  if (!r.ok || j.error_key) throw I18N.err(j);
  return j;
}

/** the table of the rows; `open` holds the stems of the files of the session */
function table(/** @type {any} */ d, /** @type {Set<string>} */ open, /** @type {string} */ name) {
  const rows = /** @type {any[]} */ (d.rows || []);
  const heads = ["seq.h.row", "seq.h.vial", "seq.h.id", "seq.h.raw", "seq.h.method", "seq.h.inj", "seq.h.dil", "seq.h.labels", "seq.h.comment"];
  const num = new Set(["seq.h.row", "seq.h.inj", "seq.h.dil"]);
  /** the method by its file name; the whole path is in the tooltip */
  const method = (/** @type {any} */ m) => (m ? `<span title="${EH(String(m))}">${EH(String(m).split(/[\\/]/).pop())}</span>` : "");
  const th = heads.map(h => `<th scope="col"${num.has(h) ? ' class="num"' : ""}>${EH(t(h))}</th>`).join("");
  const tr = rows.slice(0, MAX_ROWS).map(r => {
    const here = r.raw_file && open.has(stem(r.raw_file));
    const raw = `${cell(r.raw_file)}${here ? ` <span class="muted sm" title="${EH(t("seq.open.tip"))}">${EH(t("seq.open"))}</span>` : ""}`;
    const labels = (r.user_labels || []).filter((/** @type {string} */ x) => x).join(", ");
    return `<tr><td class="num">${cell(r.row)}</td><td>${cell(r.vial)}</td><td>${cell(r.sample_id)}</td><td>${raw}</td><td style="overflow-wrap:anywhere">${method(r.instrument_method)}</td>`
      + `<td class="num">${cell(r.injection_volume)}</td><td class="num">${cell(r.dilution)}</td><td>${cell(labels)}</td><td>${cell(r.comment)}</td></tr>`;
  }).join("");
  const more = rows.length > MAX_ROWS ? `<p class="muted sm">${EH(t("seq.more", { n: MAX_ROWS, total: rows.length }))}</p>` : "";
  const r = d.read || {}, cut = r.rows_declared != null && r.rows_read < r.rows_declared ? `<p role="status">${EH(t("seq.cut", { read: r.rows_read, declared: r.rows_declared }))}</p>` : "";
  const head = `<p role="status">${EH(t("seq.counts", { n: rows.length }))}</p>`;
  return head + cut + `<div style="overflow:auto;max-height:60vh" tabindex="0" role="region" aria-label="${EH(t("seq.caption", { name }))}"><table class="qq-tab" id="seq-table"><caption class="sr-only">${EH(t("seq.caption", { name }))}</caption><thead><tr>${th}</tr></thead><tbody>${tr}</tbody></table></div>` + more;
}

/** one side and role of `around` in `run_order/1`: the text of its row */
const NEAR = /** @type {Record<string, () => string>} */ ({ "before blank": () => t("seq.m.blankBefore"), "after blank": () => t("seq.m.blankAfter"),
  "before standard": () => t("seq.m.stdBefore"), "after standard": () => t("seq.m.stdAfter") });

/** `run_order/1` as label and text pairs for the Method window */
function orderRows(/** @type {any} */ o) {
  const out = /** @type {[string, string][]} */ ([[t("seq.m.row"), t("seq.m.rowOf", { n: o.position, total: o.rows, file: o.sequence })]]);
  if (o.matches > 1) out.push([t("seq.m.row"), t("seq.m.matches", { n: o.matches })]);
  for (const a of o.around || []) {
    const name = a.conc != null ? t("seq.m.withConc", { name: a.name, conc: a.conc, unit: a.unit }) : a.name;
    out.push([NEAR[`${a.where} ${a.role}`](), t("seq.m.near", { name, n: a.position })]);
  }
  // only what the sequence plans differently: the run's own values are already in the window
  for (const d of o.differences || []) {
    if (d.key === "injection_uL") out.push([t("seq.m.injPlanned"), t("seq.m.uL", { v: METODO_DOC.shown(d.sequence) })]);
    else out.push([t("seq.m.methodPlanned"), String(d.sequence)]);
  }
  return out;
}

const SEQUENCE = {
  /** the rows that say where the run of the item `f` sits in the one of the `files` that names it; none when no file does, or a file cannot be read.
   * The same run names come back in later sequences: the one that plans what the run recorded (`sample`, `method/1`) wins over the first loaded. */
  async runRows(/** @type {File[]} */ files, /** @type {{ file: string }} */ f, /** @type {any} */ sample = {}) {
    let best = null;
    for (const file of files) {
      try {
        const o = await read(file, { name: f.file.replace(/#.*$/, ""), injection_uL: sample.injection_uL, method_file: sample.method_file });
        if (o.found && (!best || o.differences.length < best.differences.length)) best = o;
      } catch (_) { /* the Sequence window says why the file cannot be read */ }
    }
    return best ? orderRows(best) : [];
  },

  /** shows each sequence file in the window of the page, the last one on top; `files` are File objects */
  async open(/** @type {File[]} */ files) {
    if (typeof AVVIO !== "undefined" && !(await AVVIO.pronto())) return;       // the engine answers api/sequence once it is ready
    for (const f of files) {
      const put = (/** @type {string} */ html) => { const b = document.getElementById("bigbody"); if (b) b.innerHTML = html; };
      W.big(t("seq.title", { name: f.name }), `<p role="status">${EH(t("seq.working"))}</p>`);
      try {
        const open = new Set(((W.ST && W.ST.files) || []).map((/** @type {{ name: string }} */ x) => stem(x.name)));
        put(table(await read(f), open, f.name));
      } catch (e) {
        put(`<p role="alert">${EH(t("seq.fail", { detail: String((e && /** @type {any} */ (e).message) || e) }))}</p>`);
      }
    }
  },
};
W.SEQUENCE = SEQUENCE;
