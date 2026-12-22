// @ts-check
// One optional run. Keep parsing and the shared Rust report cache off the UI thread.
self.onmessage = async ({ data }) => {
  try {
    const base = new URL("../../wasm-feat/", self.location.href);
    const { flowtab } = await (await fetch(new URL("manifest.json", base))).json();
    const bytes = await (await fetch(new URL(flowtab.wasm, base))).arrayBuffer();
    const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    if (Array.from(hash, b => b.toString(16).padStart(2, "0")).join("") !== flowtab.sha256) throw Error();
    const mod = await import(new URL(flowtab.js, base).href);
    await mod.default({ module_or_path: bytes });
    const parse = (/** @type {any} */ v) => typeof v === "string" ? JSON.parse(v) : v;
    const extra = data.supplement ? JSON.parse(await data.supplement.text()) : {};
    const reports = Object.fromEntries(Object.keys(data.reports).map(id => [id, extra.reports?.[id] ?? {}]));
    const request = { schema: "flow-report-input/1", reports, samples: extra.samples ?? parse(data.samples),
      columns: extra.columns, quantities: extra.quantities,
      provenance: parse(data.provenance), attrib: data.attrib };
    const session = new mod.ReportSession();
    try {
      const result = session.run(new TextEncoder().encode(JSON.stringify(request)));
      self.postMessage({ result: JSON.parse(result) });
    } finally { session.free(); }
  } catch (_) { self.postMessage({ failed: true }); }
};
