//! Flow in the start check of the real window (`MZLAB_SMOKE_FLOW`, only beside `MZLAB_SMOKE`): once the files given on the command line are open, the
//! page runs the batch of the Flow button on them (`QTOOLS.ensure`, `flowBoot`, `F.goLate`, `F.batch.fromData/preflight/start`) and the report says how
//! each group ended and how big its table is. The bytes come back through `F.batch.read`, so the route and the address of the web view are checked too
//! (`http://mzlab.localhost/` on Windows, `mzlab://localhost/` elsewhere). Driver: tests/e2e_smoke.py. Without the variable nothing here is injected.

/// Whether this run also drives Flow.
pub fn on() -> bool {
    super::smoke::report_file().is_some()
        && std::env::var_os("MZLAB_SMOKE_FLOW").is_some_and(|v| !v.is_empty())
}

/// Starts the batch once the files are open and holds the report back until it ends (a failure is reported as its error key).
pub const RUN: &str = r#"
  if (opened && !window.__smokeFlow) {
    window.__smokeFlow = 1;
    (async () => {
      const t0 = performance.now();
      // what the engine route answers the page: a check that fails here, and not in the batch, is the route of the web view and not Flow
      const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
      window.__smokeFlowRoute = await fetch(base + "rpc", { method: "POST", body: JSON.stringify({ op: "flow/batch/room" }) })
        .then(async r => ({ status: r.status, head: (await r.text()).slice(0, 60) }), e => ({ error: String((e && e.message) || e) }));
      // the plan compiler is a module of its own (`wasm-feat/flowplan`): a folder built without it cannot run a batch, and says so instead of failing on its first fetch
      const man = await fetch("static/wasm-feat/manifest.json").then(r => r.json()).catch(() => null);   // a folder without it answers the page itself, which is no JSON
      if (!man || !man.flowplan) return { skipped: "no flowplan module in the folder of the app" };
      await window.QTOOLS.ensure();
      const { F } = await window.QTOOLS.flowBoot(window.QTOOLS.ctx);
      F.goLate(); await F.whenLate;
      const q = await F.batch.fromData();
      const planned = (await F.batch.preflight(q)).groups.length;
      const r = await F.batch.start(q);
      const groups = [];
      for (const g of r.doc.groups) {
        const left = (r.groups || []).find(x => x.group === g.group) || { files: [] };
        const table = (left.files || []).find(f => /\.csv$/i.test(f.name)) || null;
        groups.push({ group: g.group, state: g.state, table: table && table.name,
          rows: table ? table.text.trimEnd().split("\n").length - 1 : 0,
          bytes: table ? (await F.batch.read(g.run + "/" + table.name)).length : 0 });
      }
      return { schema: r.doc.schema, planned, groups, route: window.__smokeFlowRoute, inputs: q.files.length, unreadable: q.unreadable.length, ms: Math.round(performance.now() - t0) };
    })().then(v => { window.__smokeFlowOut = v; }, e => { window.__smokeFlowOut = { error: String((e && (e.key || e.message)) || e), route: window.__smokeFlowRoute }; });
  }
  if (opened && !final && !window.__smokeFlowOut) return;
"#;

/// The answer of the batch in the report.
pub const STATE: &str =
    r#"state.flow = window.__smokeFlowOut || { error: "the batch did not finish in time" };"#;
