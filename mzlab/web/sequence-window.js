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

/** the `sequence/1` document of a file; an engine error is thrown with its message from the catalog */
async function read(/** @type {File} */ f) {
  if (f.size > MAX_BYTES) throw new Error(t("seq.tooBig", { name: f.name }));
  const r = await fetch("api/sequence", { method: "POST", body: JSON.stringify({ name: f.name, data: await base64(f) }) });
  const j = JSON.parse(await r.text());
  if (!r.ok || j.error_key) throw I18N.err(j);
  return j;
}

/** the table of the rows; `open` holds the stems of the files of the session */
function table(/** @type {any} */ d, /** @type {Set<string>} */ open, /** @type {string} */ name) {
  const rows = /** @type {any[]} */ (d.rows || []);
  const heads = ["seq.h.row", "seq.h.vial", "seq.h.id", "seq.h.raw", "seq.h.method", "seq.h.inj", "seq.h.dil", "seq.h.labels", "seq.h.comment"];
  const num = new Set(["seq.h.row", "seq.h.inj", "seq.h.dil"]);
  const th = heads.map(h => `<th scope="col"${num.has(h) ? ' class="num"' : ""}>${EH(t(h))}</th>`).join("");
  const tr = rows.slice(0, MAX_ROWS).map(r => {
    const here = r.raw_file && open.has(stem(r.raw_file));
    const raw = `${cell(r.raw_file)}${here ? ` <span class="muted sm" title="${EH(t("seq.open.tip"))}">${EH(t("seq.open"))}</span>` : ""}`;
    const labels = (r.user_labels || []).filter((/** @type {string} */ x) => x).join(" · ");
    return `<tr><td class="num">${cell(r.row)}</td><td>${cell(r.vial)}</td><td>${cell(r.sample_id)}</td><td>${raw}</td><td><code style="overflow-wrap:anywhere">${cell(r.instrument_method)}</code></td>`
      + `<td class="num">${cell(r.injection_volume)}</td><td class="num">${cell(r.dilution)}</td><td>${cell(labels)}</td><td>${cell(r.comment)}</td></tr>`;
  }).join("");
  const more = rows.length > MAX_ROWS ? `<p class="muted sm">${EH(t("seq.more", { n: MAX_ROWS, total: rows.length }))}</p>` : "";
  const r = d.read || {}, cut = r.rows_declared != null && r.rows_read < r.rows_declared ? `<p role="status">${EH(t("seq.cut", { read: r.rows_read, declared: r.rows_declared }))}</p>` : "";
  const warn = (d.warnings || []).length ? `<p class="muted sm" role="status">${EH(t("seq.warn", { n: d.warnings.length }))}</p>` : "";
  const head = `<p role="status">${EH(t("seq.counts", { n: rows.length, version: (d.origin || {}).version ?? "?" }))}</p>`;
  return head + cut + warn + `<div style="overflow:auto;max-height:60vh" tabindex="0" role="region" aria-label="${EH(t("seq.caption", { name }))}"><table class="qq-tab" id="seq-table"><caption class="sm muted" style="text-align:left">${EH(t("seq.caption", { name }))}</caption><thead><tr>${th}</tr></thead><tbody>${tr}</tbody></table></div>` + more;
}

const SEQUENCE = {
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
