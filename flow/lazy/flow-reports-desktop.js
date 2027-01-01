// @ts-check
// The reports of a run in the app: the same steps of worker-flow-reports.js, over the route `flow/reports` of the native engine, so the package
// carries no report module (#7518). The page sees a worker: it posts the same message and reads the same answer.
const G = /** @type {any} */ (globalThis);
const enc = new TextEncoder(), dec = new TextDecoder();

/** @param {string} json the body of the POST: the report input itself @param {string} [query] `op` and `run` of the route, which cannot travel in the body @returns {Promise<string>} */
const ask = async (json, query = "") => dec.decode(await G.FLOW.desktopRaw("flow/reports" + (query && "?" + query), enc.encode(json)));

/** The report input of one request, as worker-flow-reports.js builds it. @param {any} data @param {any} extra */
function input(data, extra) {
  const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
  const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
  // Tolerances of the proposal are not settings of the report: it only takes the campaigns, and then the tracks.
  const asked = reports.emerging?.campaigns && !reports.emerging.mappings ? reports.emerging : null;
  if (asked) reports.emerging = { campaigns: asked.campaigns };
  const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
    columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background, tables: extra.tables,
    provenance: parse(data.provenance), attrib: data.attrib };
  return { request, reports, asked };
}

/** A stand-in for the worker of the reports, with the native engine. The page keeps its `postMessage`, `onmessage`, `onerror` and `terminate`. */
export function createReportWorker() {
  const w = /** @type {any} */ ({ onmessage: null, onerror: null });
  let active = false;
  const batch = async (/** @type {any} */ request) => {
    active = true;
    try { return await ask(JSON.stringify(request)); }
    finally { active = false; }
  };
  let dropped = false;                 // the dialog closed or the page cancelled: the answer of a request already sent is dropped
  w.terminate = () => {
    if (dropped) return;
    dropped = true;
    if (!active) return;
    ask("{}", "op=progress")                                   // the run number of the batch that runs, then its cancel
      .then(s => { const o = JSON.parse(s); return active && o.running ? ask("{}", "op=cancel&run=" + o.run) : null; })
      .catch(() => { /* nothing runs any more */ });
  };
  w.postMessage = (/** @type {any} */ data) => {
    if (dropped) return;
    (async () => {
      const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
      if (dropped) return;
      const { request, reports, asked } = input(data, extra);
      if (data.check) return { ready: JSON.parse(await ask(JSON.stringify(request), "op=ready")) };      // only what each report misses
      let result = await batch(request), map = null;
      if (dropped) return;
      // The emerging-signals report reads explicit tracks. Given the campaigns in time order, propose them and run the report again on them.
      if (asked) {
        map = JSON.parse(await ask(JSON.stringify({ attrib: data.attrib, files: JSON.parse(result).inputs.files, settings: asked }), "op=map"));
        if (dropped) return;
        const sha = new Uint8Array(await crypto.subtle.digest("SHA-256", enc.encode(JSON.stringify(map.mappings))));
        if (dropped) return;
        const history = "proposed:" + Array.from(sha, b => b.toString(16).padStart(2, "0")).join("");
        result = await batch({ ...request, reports: { ...reports, emerging: { campaigns: asked.campaigns, mappings: map.mappings, sources: { history } } } });
      }
      // m/z and RT of the rows of the other tables: the page opens their injections too
      const places = Object.values(extra.tables ?? {}).flatMap((/** @type {any} */ v) => v.attrib.rows);
      return { result: JSON.parse(result), map, places };
    })().then(
      answer => { if (!dropped) w.onmessage?.({ data: answer }); },
      e => { if (!dropped) w.onmessage?.({ data: { failed: e?.key ? JSON.stringify({ error_key: e.key, params: e.params }) : String(e?.message || e) } }); },      // the page says why with U.reason
    );
  };
  return w;
}
