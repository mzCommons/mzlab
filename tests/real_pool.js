// The pool of the page as feat-worker.js really behaves: `ident` and the ops flow_series_csv / flow_table_polarity / flow_union_log / flow_pair / flow_suspects / flow_companions / flow_mrm are cut out of the worker's source and run against a mock of the
// .wasm module, so a runner that reads the wrong shape of the answer (`ident` gives `r.text` unless `full`) fails here. Used by flow_web_*_node.js.
const fs = require("fs");
const path = require("path");
module.exports = (root, flowtab, interp, flowstat) => {
  const src = fs.readFileSync(path.join(root, "TP_Mine/files/feat-worker.js"), "utf8");
  const cut = (re, what) => { const m = re.exec(src); if (!m) throw new Error("feat-worker.js: " + what + " not found"); return m[1]; };
  const identSrc = cut(/ident: (\(mod, op, m, full\) => submit\([\s\S]*?return full \? r : r\.text; \}, undefined, m\.paths \|\| m\.path\)),/, "ident");
  const opSeries = cut(/OPS\.flow_series_csv = (async m => \(\{[^\n]*?\}\));/, "OPS.flow_series_csv");
  const opPol = cut(/OPS\.flow_table_polarity = (async m => \(\{[^\n]*?\}\));/, "OPS.flow_table_polarity");
  const opLog = cut(/OPS\.flow_union_log = (async m => \(\{[^\n]*?\}\));/, "OPS.flow_union_log");
  const opPair = cut(/OPS\.flow_pair = (async m => \(\{[^\n]*?\}\));/, "OPS.flow_pair");
  const opSusp = cut(/OPS\.flow_suspects = (async m => \(\{[^\n]*?\}\));/, "OPS.flow_suspects");
  const opComp = cut(/OPS\.flow_companions = (async m => \{[\s\S]*?\});\s+OPS\.dig_lr/, "OPS.flow_companions");
  const opMrm = cut(/OPS\.flow_mrm = (async m => \{[^\n]*\});   \/\//, "OPS.flow_mrm");
  const ownSrc = cut(/^const own = (b => [^\n]*?);$/m, "own"), u8Src = cut(/ u8 = (b => \(b instanceof Uint8Array \? b : new Uint8Array\(b\)\)),/, "u8");   // the helpers of the one-copy rule
  const own = new Function("return " + ownSrc)(), u8 = new Function("return " + u8Src)();
  const OPS = {}, mods = { flowtab, interp, flowstat };
  OPS.flow_series_csv = new Function("mods", "u8", "return " + opSeries)(mods, u8);
  OPS.flow_table_polarity = new Function("mods", "u8", "return " + opPol)(mods, u8);
  OPS.flow_union_log = new Function("mods", "u8", "return " + opLog)(mods, u8);
  OPS.flow_pair = new Function("mods", "u8", "return " + opPair)(mods, u8);
  OPS.flow_suspects = new Function("mods", "u8", "return " + opSusp)(mods, u8);
  OPS.flow_companions = new Function("mods", "JSON", "u8", "return " + opComp)(mods, JSON, u8);
  OPS.flow_mrm = new Function("mods", "JSON", "blobReader", "return " + opMrm)(mods, JSON, blobs => blobs);
  const submit = fn => fn({}, async () => {});
  const call = async (slot, msg) => OPS[msg.op](msg);
  return { ident: new Function("submit", "call", "own", "return " + identSrc)(submit, call, own) };
};
