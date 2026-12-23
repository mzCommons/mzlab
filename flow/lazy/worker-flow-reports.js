// @ts-check
// One optional run, or the inclusion list of one reviewed action. Keep parsing and the shared Rust report cache off the UI thread.
import { load } from "./worker-flow-wasm.js";

/** The engines of this worker live as long as the worker: a second run reads what the first one kept. @type {Promise<{mod: any, session: any, payloads: any, sessionOfPayloads: any}> | null} */
let kept = null;
async function engines() {
  const mod = await load("flowtab");
  const payloads = await load("flowreports");
  return { mod, session: new mod.ReportSession(), payloads, sessionOfPayloads: payloads?.PayloadSession ? new payloads.PayloadSession() : null };
}

self.onmessage = async ({ data }) => {
  try {
    if (data.inclusion) {
      const engines = await load("flowreports");
      self.postMessage({ csv: engines.flow_follow_inclusion(JSON.stringify(data.inclusion.payload), data.inclusion.id) });
      return;
    }
    const { session, payloads, sessionOfPayloads } = await (kept ??= engines());
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    // Tolerances of the proposal are not settings of the report: it only takes the campaigns, and then the tracks.
    const asked = reports.emerging?.campaigns && !reports.emerging.mappings ? reports.emerging : null;
    if (asked) reports.emerging = { campaigns: asked.campaigns };
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background,
      provenance: parse(data.provenance), attrib: data.attrib };
    {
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
      // Older offline builds provide only readiness. Never present an unverified engine result.
      const enriched = sessionOfPayloads ? sessionOfPayloads.run(result) : payloads ? payloads.flow_report_payloads(result) : result;
      self.postMessage({ result: JSON.parse(enriched), map });
    }
  } catch (e) { kept = null; self.postMessage({ failed: String(e) }); }
};
