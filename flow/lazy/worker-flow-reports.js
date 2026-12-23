// @ts-check
// One dialog, or the inclusion list of one reviewed action. Keep parsing and the shared Rust report caches off the UI thread; they live as long as this worker.
import { load } from "./worker-flow-wasm.js";

async function open() {
  const [tab, engine] = await Promise.all([load("flowtab"), load("flowreports")]);
  return { session: new tab.ReportSession(), engine, payloads: engine?.PayloadSession ? new engine.PayloadSession() : null };
}
/** @type {ReturnType<typeof open> | undefined} */ let opened;

self.onmessage = async ({ data }) => {
  try {
    if (data.inclusion) {
      const engines = await load("flowreports");
      self.postMessage({ csv: engines.flow_follow_inclusion(JSON.stringify(data.inclusion.payload), data.inclusion.id) });
      return;
    }
    const { session, engine, payloads } = await (opened ??= open());
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    // Tolerances of the proposal are not settings of the report: it only takes the campaigns, and then the tracks.
    const asked = reports.emerging?.campaigns && !reports.emerging.mappings ? reports.emerging : null;
    if (asked) reports.emerging = { campaigns: asked.campaigns };
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background, tables: extra.tables,
      provenance: parse(data.provenance), attrib: data.attrib };
    const run = (/** @type {any} */ q) => session.run(new TextEncoder().encode(JSON.stringify(q)));
    let result = run(request), map = null;
    // The emerging-signals report reads explicit tracks. Given the campaigns in time order, propose them and run the report again on them.
    if (asked) {
      const em = await load("flowemerging");
      if (!em) throw Error("flowemerging");
      map = JSON.parse(em.flow_report_map(JSON.stringify({ attrib: data.attrib, files: JSON.parse(result).inputs.files, settings: asked })));
      const sha = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(map.mappings))));
      const history = "proposed:" + Array.from(sha, b => b.toString(16).padStart(2, "0")).join("");
      result = run({ ...request, reports: { ...reports, emerging: { campaigns: asked.campaigns, mappings: map.mappings, sources: { history } } } });
    }
    // Older offline builds have no session, or only readiness. Never present an unverified engine result.
    const enriched = payloads ? payloads.run(result) : engine ? engine.flow_report_payloads(result) : result;
    // m/z and RT of the rows of the other tables: the page opens their injections too
    const places = Object.values(extra.tables ?? {}).flatMap((/** @type {any} */ v) => v.attrib.rows);
    self.postMessage({ result: JSON.parse(enriched), map, places });
  } catch (e) { self.postMessage({ failed: String(e) }); }
};
