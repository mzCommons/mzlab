// @ts-check
// One optional run, or the inclusion list of one reviewed action. Keep parsing and the shared Rust report cache off the UI thread.
import { load } from "./worker-flow-wasm.js";

self.onmessage = async ({ data }) => {
  try {
    if (data.inclusion) {
      const engines = await load("flowreports");
      self.postMessage({ csv: engines.flow_follow_inclusion(JSON.stringify(data.inclusion.payload), data.inclusion.id) });
      return;
    }
    const mod = await load("flowtab");
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background,
      provenance: parse(data.provenance), attrib: data.attrib };
    const session = new mod.ReportSession();
    try {
      const result = session.run(new TextEncoder().encode(JSON.stringify(request)));
      // Older offline builds provide only readiness. Never present an unverified engine result.
      const payloads = await load("flowreports");
      const enriched = payloads ? payloads.flow_report_payloads(result) : result;
      self.postMessage({ result: JSON.parse(enriched) });
    } finally { session.free(); }
  } catch (e) { self.postMessage({ failed: String(e) }); }
};
