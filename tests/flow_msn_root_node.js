// What flow/lazy/flow-web-msn.js asks the engine for. usage: node flow_msn_root_node.js '<JSON list of params>' | node flow_msn_root_node.js plan <plan.json>
// The first form prints the JSON list of the query strings of api/msn_grafo; `plan` runs every MSn step of the plan with a fetch that only takes note, and prints {step id: URL}.
// `search <plan.json> <msn-lib/1 file>` does the same for the spectra.match steps, with that library as the one of the user, and prints {step id: query string of msnlib_search}.
// See tests/test_flow_msn_root.py, tests/test_flow_msn_params.py and tests/test_msngrafo_wasm.py.
const fs = require("fs"), path = require("path");
globalThis.FLOW = {};
const source = n => fs.readFileSync(path.join(__dirname, "..", n), "utf8");
for (const n of ["registry", "inputs", "compare", "web-msn"]) new Function(source(`flow/lazy/flow-${n}.js`)).call(globalThis);
const M = globalThis.FLOW.webMsn;
if (process.argv[2] === "plan") {
  const plan = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
  (async () => {
    const asked = {};
    for (const inst of plan.steps) {
      globalThis.fetch = async url => { asked[inst.id] = String(url); return new Response('{"nodes":[{}]}'); };
      await M.one(inst, { plan, k: 0 });
    }
    process.stdout.write(JSON.stringify(asked));
  })();
} else if (process.argv[2] === "search") {
  const plan = JSON.parse(fs.readFileSync(process.argv[3], "utf8")), lib = fs.readFileSync(process.argv[4], "utf8");
  const reg = globalThis.FLOW.registry(["steps-1", "steps-attributio-1", "steps-tabui-1", "steps-cli-1"].map(n => JSON.parse(source(`docs/schemi/${n}.json`))));
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { storage: { getDirectory: async () => ({ getFileHandle: async () => ({ getFile: async () => new Blob([lib]) }) }) } } });
  (async () => {
    const asked = {};
    for (const inst of plan.steps.filter(i => i.step.startsWith("spectra.match@"))) {
      // the route makes the query of the engine from the body in this way (cercaRoute, mzlab/web/rust-msngrafo-pagina.js)
      globalThis.fetch = async (url, init) => {
        const { library, ...rest } = JSON.parse(init.body), q = new URLSearchParams();
        if (url !== "api/msnlib/search" || library !== lib) throw new Error("not the search of the library: " + url);
        for (const [n, v] of Object.entries(rest)) q.set(n, typeof v === "object" ? JSON.stringify(v) : String(v));
        asked[inst.id] = q.toString(); return new Response("{}");
      };
      await M.one(inst, { plan, k: 0, reg });
    }
    process.stdout.write(JSON.stringify(asked));
  })();
} else process.stdout.write(JSON.stringify(JSON.parse(process.argv[2]).map(params => M.graphQuery({ id: "g", params }, 0).toString())));
