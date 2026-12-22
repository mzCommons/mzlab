// Lists the functions of the site scripts and says which ones the browser ran. Uses the acorn that ships inside Node, so nothing is installed:
// node --expose-internals --no-warnings functions.mjs SITE_STATIC RUNS_DIR < pairs.json (pairs: [[source path, served path under static/], ...]) > functions.json
// The served script is shrunk but parses to the same tree as its source (js_min_check.mjs): function N of one is function N of the other.
import { createRequire } from "node:module";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const { parse } = createRequire(import.meta.url)("internal/deps/acorn/acorn/dist/acorn");
const [site, runs] = process.argv.slice(2);
const nameOf = n => !n ? "" : n.name ?? (n.type === "MemberExpression" ? (n.computed ? "" : `${nameOf(n.object)}.${n.property.name}`) : n.type === "ThisExpression" ? "this" : n.value != null ? String(n.value) : "");

/** Every function of a script in source order: name, line range, offsets, and whether it calls out by itself. */
function functions(text) {
  let tree;
  try { tree = parse(text, { ecmaVersion: "latest", sourceType: "module", allowReturnOutsideFunction: true, allowHashBang: true, locations: true }); }
  catch { tree = parse(text, { ecmaVersion: "latest", sourceType: "script", allowReturnOutsideFunction: true, locations: true }); }
  const out = [];
  (function walk(n, hint, outer) {
    if (Array.isArray(n)) { for (const x of n) walk(x, hint, outer); return; }
    if (!n || typeof n.type !== "string") return;
    if (/Function/.test(n.type)) {
      const own = nameOf(n.id) || hint;
      const f = { name: own || `(in ${outer || "the script"})`, start: n.start, end: n.end, line: n.loc.start.line, last: n.loc.end.line, named: !!own };
      out.push(f);
      walk(n.params, "", f.name); walk(n.body, "", own || outer);
      return;
    }
    for (const k of Object.keys(n)) {
      if (k === "type" || k === "loc" || k === "start" || k === "end") continue;
      const h = n.type === "VariableDeclarator" && k === "init" ? nameOf(n.id) : n.type === "AssignmentExpression" && k === "right" ? nameOf(n.left)
        : (n.type === "Property" || n.type === "MethodDefinition" || n.type === "PropertyDefinition") && k === "value" ? nameOf(n.key) : "";
      if (typeof n[k] === "object") walk(n[k], h, outer);
    }
  })(tree, "", "");
  return out;
}

// name of a script -> what each browser ran of it. By name and not by path: a test may serve a script from a folder of its own, shrunk or as it is in the source
const ran = new Map(), inline = new Set();
for (const f of readdirSync(runs).filter(f => f.endsWith(".json"))) {
  for (const [url, list] of Object.entries(JSON.parse(readFileSync(join(runs, f), "utf8")))) {
    const name = url.replace(/[?#].*$/, "").split("/").pop();
    const line = list.sort().join(" ");
    if (url.startsWith("inline/")) { if (list.length > 4) inline.add(line); continue; }
    if (!ran.has(name)) ran.set(name, new Set());
    ran.get(name).add(line);
  }
}
const result = {}, trouble = [];
for (const [src, served] of JSON.parse(readFileSync(0, "utf8"))) {
  let a, b;
  try { a = functions(readFileSync(src, "utf8")); b = functions(readFileSync(join(site, served), "utf8")); } catch (e) { trouble.push(`${src}: ${e.message}`); continue; }
  if (a.length !== b.length) { trouble.push(`${src}: ${a.length} functions, served ${b.length}`); continue; }
  const texts = [b, a].map(list => { const at = new Map(); list.forEach((f, i) => at.set(f.end, [...at.get(f.end) ?? [], [f, i]])); return at; });
  const hit = new Set();
  let loaded = false;
  for (const line of [...ran.get(served.split("/").pop()) ?? [], ...inline]) {
    const all = line.split(" ").filter(Boolean).map(r => r.split("-").map(Number)), last = Math.max(...all.map(([, end]) => end));
    const spans = all.filter(([start, end]) => start || end !== last);       // the widest is the script itself
    const known = texts.map(at => spans.filter(([, end]) => at.has(end)).length), k = known[1] > known[0] ? 1 : 0;
    if (known[k] < 0.8 * spans.length) continue;        // another script with the same name
    loaded = true;
    for (const [start, end] of spans) {
      const same = texts[k].get(end);       // `a => b => c`: several functions end together
      if (same) hit.add(same.reduce((x, y) => Math.abs(y[0].start - start) < Math.abs(x[0].start - start) ? y : x)[1]);
    }
  }
  result[src] = { loaded, functions: a.map((f, i) => ({ name: f.name, line: f.line, last: f.last, size: f.end - f.start, named: f.named, run: hit.has(i) })) };
}
process.stdout.write(JSON.stringify({ files: result, trouble }));
