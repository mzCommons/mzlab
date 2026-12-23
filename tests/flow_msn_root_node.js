// What flow/lazy/flow-web-msn.js asks the engine for. usage: node flow_msn_root_node.js '<JSON list of params>' | node flow_msn_root_node.js plan <plan.json>
// The first form prints the JSON list of the query strings of api/msn_grafo; `plan` runs every MSn step of the plan with a fetch that only takes note, and prints {step id: URL}.
// See tests/test_flow_msn_root.py, tests/test_flow_msn_params.py and tests/test_msngrafo_wasm.py.
const fs = require("fs"), path = require("path");
globalThis.FLOW = {};
new Function(fs.readFileSync(path.join(__dirname, "../flow/lazy/flow-web-msn.js"), "utf8")).call(globalThis);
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
} else process.stdout.write(JSON.stringify(JSON.parse(process.argv[2]).map(params => M.graphQuery({ id: "g", params }, 0).toString())));
