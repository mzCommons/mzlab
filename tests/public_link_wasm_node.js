// Runs the cases of tests/data/public_link on the .wasm of the site (crates/mzlab-publink-wasm, wasm-bindgen --target nodejs) and prints what each gives.
// See tests/test_parity_public_link.py. usage: node public_link_wasm_node.js <pkg dir> <data dir>
const fs = require("fs");
const path = require("path");
const mod = require(path.join(process.argv[2], "mzlab_publink_wasm.js"));
const file = n => fs.readFileSync(path.join(process.argv[3], n));
const attempt = f => { try { return f() ?? null; } catch (e) { return JSON.parse(e).error_key; } };
const out = JSON.parse(file("cases.json")).map(c => attempt(() => {
  const r = new mod.PublicRecord(c.link), asks = [];
  for (let u; (u = r.ask());) { asks.push(u); r.take(new Uint8Array(file(c.answer))); }
  return { asks, doc: r.json() };
}));
// the check of a file: whole, another content of the same size, cut short
const r = new mod.PublicRecord("zenodo:7000001"); r.take(new Uint8Array(file("zenodo.json")));
const url = JSON.parse(r.json()).runs[0].files[0].url, bytes = s => new TextEncoder().encode(s);
const check = parts => attempt(() => { const k = r.check(url); for (const p of parts) k.add(bytes(p)); k.end(); });
process.stdout.write(JSON.stringify({ out, checks: [["he", "llo"], ["hellO"], ["hell"], ["hello!"]].map(check), unknown: r.check("https://zenodo.org/x") === undefined,
  hosts: ["https://zenodo.org/a", "https://zenodo.org.example.org/a", "http://zenodo.org/a", "https://example.org/"].map(u => mod.public_host(u)) }));
