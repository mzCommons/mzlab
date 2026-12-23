// @ts-check
// One dialog. Keep parsing and the shared Rust report caches off the UI thread; they live as long as this worker.
import { load } from "./worker-flow-wasm.js";

async function open() {
  const [tab, engine] = await Promise.all([load("flowtab"), load("flowreports")]);
  return { session: new tab.ReportSession(), engine, payloads: engine?.PayloadSession ? new engine.PayloadSession() : null };
}
/** @type {ReturnType<typeof open> | undefined} */ let opened;

self.onmessage = async ({ data }) => {
  try {
    const { session, engine, payloads } = await (opened ??= open());
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background, tables: extra.tables,
      provenance: parse(data.provenance), attrib: data.attrib };
    const result = session.run(new TextEncoder().encode(JSON.stringify(request)));
    // Older offline builds have no session, or only readiness. Never present an unverified engine result.
    const enriched = payloads ? payloads.run(result) : engine ? engine.flow_report_payloads(result) : result;
    // m/z and RT of the rows of the other tables: the page opens their injections too
    const places = Object.values(extra.tables ?? {}).flatMap((/** @type {any} */ v) => v.attrib.rows);
    self.postMessage({ result: JSON.parse(enriched), places });
  } catch (_) { self.postMessage({ failed: true }); }
};
