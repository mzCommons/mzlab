// @ts-check
// One dialog. Keep parsing and the shared Rust report cache off the UI thread.
async function openReports() {
  const base = new URL("../../wasm-feat/", self.location.href);
  const { flowtab, flowreports } = await (await fetch(new URL("manifest.json", base))).json();
  /** @param {{js:string, wasm:string, sha256:string}} entry */
  async function load(entry) {
    const wasm = new URL(entry.wasm, base), script = new URL(entry.js, base);
    if (wasm.origin !== base.origin || script.origin !== base.origin) throw Error();
    const bytes = await (await fetch(wasm, { mode: "same-origin", redirect: "error" })).arrayBuffer();
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    if (Array.from(hash, b => b.toString(16).padStart(2, "0")).join("") !== entry.sha256) throw Error();
    const mod = await import(script.href);
    await mod.default({ module_or_path: bytes });
    return mod;
  }
  const mod = await load(flowtab);
  const engine = flowreports ? await load(flowreports) : null;
  const payloads = engine?.PayloadSession ? new engine.PayloadSession() : null;
  return { session: new mod.ReportSession(), engine, payloads };
}
/** @type {ReturnType<typeof openReports> | undefined} */
let pendingReports;
self.onmessage = async ({ data }) => {
  try {
    const { session, engine, payloads } = await (pendingReports ??= openReports());
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities, known_background: extra.known_background,
      provenance: parse(data.provenance), attrib: data.attrib };
    const result = session.run(new TextEncoder().encode(JSON.stringify(request)));
    // Support older offline modules without a session or without payloads.
    const enriched = payloads ? payloads.run(result) : engine ? engine.flow_report_payloads(result) : result;
    self.postMessage({ result: JSON.parse(enriched) });
  } catch (_) { self.postMessage({ failed: true }); }
};
