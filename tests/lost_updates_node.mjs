// Two requests of a page served side by side by a worker must not undo each other. Runs the functions taken from the sources with a file store that answers late. Prints JSON.
import { readFileSync } from "node:fs";
const web = new URL("../mzlab/web/", import.meta.url), src = n => readFileSync(new URL(n, web), "utf8");
const cut = (s, from, to) => { const a = s.indexOf(from), b = s.indexOf(to, a); if (a < 0 || b < 0) throw new Error("source changed: " + from); return s.slice(a, b); };
const tick = n => new Promise(r => setTimeout(r, n));

// the loaded methods (.dam): `sync` of rust-worker-lab.js, asked twice after a removal: the second pass starts when the first has loaded one method of two
async function methods() {
  let files = ["a.dam", "b.dam", "c.dam"], held = [], reads = 0, lists = 0;
  const methodModule = async () => ({ Labs: class { constructor() { held = []; } put(n) { held = held.filter(x => x !== n).concat(n); } put_doc() {} free() {} } });
  const ARCH = { list: async () => { await tick([1, 5][lists++ % 2]); return files.map(name => ({ name, size: 1, lastModified: 1 })); }, get: async () => { await tick([1, 10, 20, 20][reads++ % 4]); return { arrayBuffer: async () => new ArrayBuffer(1) }; } };
  const body = cut(src("rust-worker-lab.js"), "  let sig = null", "  // the mzML of an item");
  const sync = new Function("ARCH", "methodModule", body + "; return sync;")(ARCH, methodModule);
  await sync(); files = ["a.dam", "b.dam"]; reads = lists = 0;
  const seen = [];
  await Promise.all([sync().then(() => seen.push([...held])), sync().then(() => seen.push([...held]))]);
  return { seen, held };
}

// the catalog of the libraries: `foldRefresh` of libreria-worker.js reads the kept copy while the catalog of the site arrives
async function catalog() {
  const body = cut(src("libreria-worker.js"), "  async function foldRefresh()", "  async function everyLibrary()");
  const FOLD = { dir: { file: async () => { await tick(10); return { text: async () => "old" }; } }, map: new Map(), infos: [], cat: null, tried: true, catTried: false };
  const run = new Function("FOLD", "setFolder", "SCARICA", "CARTELLA", body + "; return foldRefresh;")(FOLD, null, { parseCatalog: t => t }, { META: ".mzlab", scan: async () => ({ voci: [] }) });
  const r = run(); await tick(2); FOLD.cat = "new"; await r;
  const late = FOLD.cat; FOLD.cat = null; FOLD.catTried = false; await run();
  return { late, alone: FOLD.cat };
}
console.log(JSON.stringify({ methods: await methods(), catalog: await catalog() }));
