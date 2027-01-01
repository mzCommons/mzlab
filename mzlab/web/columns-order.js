// @ts-check
// The order of the runs in the sample table: the row of each run in a Thermo sequence file (`.sld`) loaded with the runs, or without one the order of acquisition.
// The Method window takes from here where one run sits (`run_order/1`). The bytes go to `api/sequence` in base64 (the lazy .wasm `sequence` in the browser, the
// native engine in the app: the same text either way, docs/agenti/sequence.md). Lazy (loadScript("m:columns-order.js")).
const W = /** @type {any} */ (window);
/** a sequence file is a few kB; more than this is not one */
const MAX_BYTES = 64 << 20;

const t = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
/** the name of a run without its folder and its extension, lower case: `C:\data\Std_1.raw` and `std_1` match */
const stem = runLabel;
const held = () => /** @type {File[]} */ ([...(W.SEQUENCES?.held.values() || [])]);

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

/** the document of each sequence file, read once; null for one that cannot be read, said when it is first read */
const docs = /** @type {Map<File, Promise<any>>} */ (new Map());
function doc(/** @type {File} */ f) {
  let d = docs.get(f);
  if (!d) docs.set(f, d = read(f).then(j => {
    const r = j.read || {};
    if (r.rows_declared != null && r.rows_read < r.rows_declared) info(EH(t("seq.cut", { read: r.rows_read, declared: r.rows_declared })));
    return j;
  }, e => { info(EH(t("seq.fail", { detail: String((e && e.message) || e) }))); return null; }));
  return d;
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


// ---------------------------------------------------------------- the column of the sample table
/** file name → place, and the sequence file it comes from ("" = the order of acquisition) */
let places = /** @type {Map<string, number>} */ (new Map()), from = "", run = 0;
const names = () => /** @type {string[]} */ (ST.files.map((/** @type {{ name: string }} */ x) => x.name));

/** the row of each open file in the sequence that names most of them; with none, the place of each by the time it was acquired */
async function places_of(/** @type {string[]} */ files) {
  let best = /** @type {{ map: Map<string, number>, file: string }} */ ({ map: new Map(), file: "" });
  for (const f of held()) {
    const d = await doc(f), rows = new Map();
    for (const r of (d && d.rows) || []) { const k = stem(r.raw_file || ""); if (k && !rows.has(k)) rows.set(k, r.row); }
    const map = new Map();
    for (const n of files) if (rows.has(stem(n))) map.set(n, rows.get(stem(n)));
    if (map.size > best.map.size) best = { map, file: f.name };
  }
  if (best.map.size) return best;
  const times = [];
  for (const n of files) { const a = await W.COLS.started(n); if (a) times.push([n, a]); }
  times.sort((a, b) => (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0));
  return { map: new Map(times.map(([n], i) => [n, i + 1])), file: "" };
}

const imported = (/** @type {string} */ name) => NB.sampleEx?.[name]?.injection_order;
const tip = (/** @type {string} */ name) => imported(name) != null ? t("seq.col.imported") : (from ? t("seq.col.fromFile", { file: from }) : t("seq.col.fromTime"));
/** writes the places into the cells of the table that is drawn */
function paint() {
  for (const td of /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll("#flist td[data-ord]"))) {
    const name = td.dataset.ord || "";
    td.textContent = ORDER.value(name); td.title = tip(name);
  }
}

const ORDER = {
  /** the column is there when there is an order to say: two files or more, or a sequence */
  shown: () => names().length > 1 || held().length > 0,
  value: (/** @type {string} */ name) => String(imported(name) ?? places.get(name) ?? ""),
  cell: (/** @type {string} */ name) => `<td class="num" data-ord="${EH(name)}" title="${EH(tip(name))}">${EH(ORDER.value(name))}</td>`,
  async refresh() {
    const mine = ++run, got = await places_of(names());
    if (mine !== run) return;
    places = got.map; from = got.file; paint();
  },
  /** takes new sequence files; `alone`: nothing came with them, so the table with the column is shown, or how to get it is said */
  async add(/** @type {File[]} */ files, /** @type {boolean} */ alone) {
    if (typeof AVVIO !== "undefined" && !(await AVVIO.pronto())) return;       // the engine answers api/sequence once it is ready
    const read_ = await Promise.all(files.map(doc));
    if (names().length) {
      renderFiles();
      if (alone) document.getElementById("samptab")?.click();
    } else if (alone && read_.some(Boolean)) W.toast?.(t("seq.kept"));
  },
  /** the rows that say where the run of the item `f` sits in the first of the sequences that names it; none when no file does, or a file cannot be read.
   * The same run names come back in later sequences: the one that plans what the run recorded (`sample`, `method/1`) wins over the first loaded. */
  async runRows(/** @type {{ file: string }} */ f, /** @type {any} */ sample = {}) {
    let best = null;
    for (const file of held()) {
      try {
        const o = await read(file, { name: f.file.replace(/#.*$/, ""), injection_uL: sample.injection_uL, method_file: sample.method_file });
        if (o.found && (!best || o.differences.length < best.differences.length)) best = o;
      } catch (_) { /* said when the sequence was given */ }
    }
    return best ? orderRows(best) : [];
  },
};
W.ORDER = ORDER;
