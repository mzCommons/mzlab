// «Download .mzML» of a .wiff sample as the engine worker writes it (rust-nativo.js toMzml): `to_mzml_with` of the `sciex` module with no optical matrix.
// node tests/mzml_scarica_node.js PKG_DIR OUT.mzML C COMPRESSION MEMBER...   (MEMBER: a path; its name in the dataset is its file name)
// MZLAB_DAD=1: with the optical matrix, the form of the file the readers module writes at the loading for the UV panel (`to_mzml`).
// MZLAB_DAD_DELAY=auto|MIN: the detector delay applied (`file convert --dad-delay`).
// MZLAB_CENTROID=1: the profile scans as centroids (the step `spectra.centroid` of `flow run`).
// MZLAB_SHA1=HEX,HEX: the SHA-1 of the user's files, one per member, as the page gives them when it reads a copy of them.
const fs = require("fs"), path = require("path");
const [pkg, out, c, comp, ...members] = process.argv.slice(2);
const w = require(path.resolve(pkg, "mzlab_lettori_wasm.js"));
const fds = members.map(m => fs.openSync(m, "r")), sizes = members.map(m => fs.statSync(m).size);
const read = (i, o, n) => { const b = Buffer.alloc(n); fs.readSync(fds[i], b, 0, n, o); return new Uint8Array(b.buffer, b.byteOffset, n); };
const fd = fs.openSync(out, "w");
let at = 0;
// an empty piece: the writer starts the file again (rust-opfs.js rawSink)
const sink = p => { if (!p.length) { fs.ftruncateSync(fd, 0); at = 0; return; } at += fs.writeSync(fd, p, 0, p.length, at); };
w.to_mzml_with(members.map(m => path.basename(m)), Float64Array.from(sizes), read, Number(c), process.env.MZLAB_DAD === "1", comp, process.env.MZLAB_DAD_DELAY || "", sink, () => {}, process.env.MZLAB_CENTROID === "1", process.env.MZLAB_SHA1 ? process.env.MZLAB_SHA1.split(",") : undefined);
fs.closeSync(fd);
