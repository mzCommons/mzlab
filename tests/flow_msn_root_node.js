// The query flow/lazy/flow-web-msn.js sends to api/msn_grafo for the parameters of a spectra.msn_graph step. usage: node flow_msn_root_node.js '<JSON list of params>'
// Prints the JSON list of the query strings; see tests/test_flow_msn_root.py and tests/test_msngrafo_wasm.py.
const fs = require("fs"), path = require("path");
globalThis.FLOW = {};
new Function(fs.readFileSync(path.join(__dirname, "../flow/lazy/flow-web-msn.js"), "utf8")).call(globalThis);
process.stdout.write(JSON.stringify(JSON.parse(process.argv[2]).map(params => globalThis.FLOW.webMsn.graphQuery({ params }, 0).toString())));
