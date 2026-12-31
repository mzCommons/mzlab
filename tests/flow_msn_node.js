// The MSn spectra of the parent on the page of the Flow compound (flow/lazy/flow-button-msn.js): the reader takes `parent.msn` out of the header of a .mzfeat and
// the section draws one figure for each spectrum, from the lowest level and energy. Prints «ok»; exit code 1 on the first failure.
const fs = require("fs"), path = require("path"), assert = require("assert");
const src = fs.readFileSync(path.resolve(__dirname, "../flow/lazy/flow-button-msn.js"), "utf8");

const spectra = [
  { id: "306@cid45", level: 2, activation: "CID", collision_energy: 45, precursor_mz: 306.1084, formula: "C14H16N3O5", scans: 2, peaks: [[217.119, 100], [261.087, 12.5]], formulas: [null, null] },
  { id: "306@cid30", level: 2, activation: "CID", collision_energy: 30, precursor_mz: 306.1084, formula: "C14H16N3O5", scans: 3, peaks: [[244.0604, 47.5], [261.087, 100]], formulas: [null, null] },
];
function feat(meta) {
  const head = Buffer.from(JSON.stringify(meta)), out = Buffer.alloc(16 + head.length);
  out.write("MZFEAT01");
  out.writeBigUInt64LE(BigInt(head.length), 8);
  head.copy(out, 16);
  return new Uint8Array(out);
}
const drawn = [];
class El { constructor(t) { this.tag = t; this.kids = []; this.dataset = {}; this.className = ""; } append(...k) { this.kids.push(...k); } }
global.document = { createElement: t => new El(t) };
global.I18N = { t: (k, p) => k + (p ? JSON.stringify(p) : "") };
global.window = global;
global.QTOOLS = { guided: { figures: { fluid: f => f(400), spectrum: (w, h, own, p, s, digits, titles) => { drawn.push({ own, titles, digits }); return new El("svg"); } } } };
new Function(src)();
const U = global.QTOOLS.guided.msn;

// the reader: the list, an empty one for no infusion, for other bytes and for none
assert.deepStrictEqual(U.read(feat({ interp: { parent: { msn: spectra } } })).map(s => s.id), ["306@cid45", "306@cid30"]);
assert.deepStrictEqual(U.read(feat({ interp: { parent: { mz: 306.1 } } })), []);
assert.deepStrictEqual(U.read(feat({ rows: 3 })), []);
assert.deepStrictEqual(U.read(new Uint8Array(40)), []);
assert.deepStrictEqual(U.read(null), []);
assert.deepStrictEqual(U.read(feat({ interp: { parent: { msn: [{ id: "x", peaks: [] }] } } })), []);

// the section: lowest energy first, one figure each, the spectrum in percent of the base peak
const part = (title, ...body) => ({ title, body });
const s = U.section(spectra, part);
assert.ok(s.title.startsWith("flow.one.msn.title") && s.title.endsWith("(2)"));
assert.deepStrictEqual(drawn.map(d => d.own.mz[0]), [244.0604, 217.119]);
assert.ok(drawn[0].titles[0].includes('"how":"CID 30"') && drawn[0].titles[0].includes('"n":3'));
assert.strictEqual(drawn[0].digits, 4);
console.log("ok");
