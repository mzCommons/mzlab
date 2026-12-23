// The scans of sample C of a dataset asked of one open reader (`NativeScans` of the engine) in a mixed order, against a new opening for each (`native_early_scan`).
// node tests/native_scans_node.js PKG_DIR C MEMBER...   Prints {"scans": how many, "same": how many with the same bytes, "outside": the error of a scan past the end}
const fs = require("fs"), path = require("path");
const [pkg, c, ...members] = process.argv.slice(2);
const w = require(path.resolve(pkg, "mzlab_wasm.js"));
const fds = members.map(m => fs.openSync(m, "r")), sizes = Float64Array.from(members.map(m => fs.statSync(m).size)), names = members.map(m => path.basename(m));
const read = (i, o, n) => { const b = Buffer.alloc(n); fs.readSync(fds[i], b, 0, n, o); return new Uint8Array(b.buffer, b.byteOffset, n); };
const kept = new w.NativeScans(names, sizes, read, Number(c), false);
const alone = k => Buffer.from(w.native_early_scan(names, sizes, read, Number(c), false, k, 0));
const head = b => JSON.parse(b.subarray(4, 4 + b.readUInt32LE(0)).toString());
const scans = head(alone(0)).scans, order = [...Array(scans).keys()].sort((a, b) => (a % 2) - (b % 2) || b - a);
let same = 0, outside = "";
try { kept.scan(scans, 0); } catch (e) { outside = JSON.parse(e).error_key; }
for (const k of [...order, order[0]]) same += alone(k).equals(Buffer.from(kept.scan(k, 0))) ? 1 : 0;
const near = head(Buffer.from(kept.scan(-1, head(alone(0)).rt))).k;
process.stdout.write(JSON.stringify({ scans, same, outside, near }));
