// @ts-strict
// An imaging mzML is two files: the `.imzML` with the text and the `.ibd` with every spectrum (docs/agenti/imzml.md). shell.js upload0 loads this module when a batch holds one of them: the `.ibd` leaves the list
// and travels on its `.imzML` (`mzlabParts`), so the pair is one sample of two members (nativo.js `members`). Same rule as crates/mzlab-lettori/src/pair.rs: same folder, same name, any case. An injection of OpenLab with a
// mass spectrometer goes the same way: `X.dx` takes `X.MSScan.bin`, `X.MSPeak.bin` and `X.MSProfile.bin`; without them it still opens. Run by node in tests/test_imzml_pair.py.

const HALF = /\.(imzml|ibd)$/i, SPECTRA = [".msscan.bin", ".mspeak.bin", ".msprofile.bin"];
const dxParts = (/** @type {FileCarica} */ f, /** @type {string} */ stem) => SPECTRA.map(e => stem.toLowerCase() + e).indexOf(f.name.toLowerCase());

/** the pairs of `files` as one file each, in the order of the list, and the names of the halves that came alone
 * @param {FileCarica[]} files @param {(f: FileCarica, stem: string) => string} keyOf the folder and the name without the extension (CartCarica.pairKey)
 * @returns {{ files: FileCarica[], alone: string[] }} */
export function pairImzml(files, keyOf) {
  /** @type {Map<string, FileCarica[]>} */
  const data = new Map(), stem = (/** @type {FileCarica} */ f) => keyOf(f, f.name.replace(HALF, ""));
  for (const f of files) if (/\.ibd$/i.test(f.name)) data.set(stem(f), [...(data.get(stem(f)) || []), f]);
  const out = [], alone = [];
  files = runParts(files, keyOf);
  for (const f of files) {
    if (/\.ibd$/i.test(f.name)) continue;
    if (!/\.imzml$/i.test(f.name) || f.mzlabNat || f.mzlabModulo || f.mzlabParts) { out.push(f); continue; }
    const ibd = data.get(stem(f))?.shift();
    if (!ibd) { alone.push(f.name); continue; }
    Object.defineProperty(f, "mzlabParts", { value: [ibd] });
    out.push(f);
  }
  for (const rest of data.values()) alone.push(...rest.map(f => f.name));
  return { files: withSpectra(out, keyOf), alone };
}

/** the `.dx` files of the list with the files of their spectra on them, which leave the list
 * @param {FileCarica[]} files @param {(f: FileCarica, stem: string) => string} keyOf @returns {FileCarica[]} */
function withSpectra(files, keyOf) {
  const taken = new Set();
  for (const f of files) {
    if (!/\.dx$/i.test(f.name) || f.mzlabNat || f.mzlabParts) continue;
    const stem = f.name.slice(0, -3), key = keyOf(f, stem);
    const parts = files.filter(x => dxParts(x, stem) >= 0 && keyOf(x, stem) === key && !taken.has(x)).sort((a, b) => dxParts(a, stem) - dxParts(b, stem));
    if (!parts.length) continue;
    for (const x of parts) taken.add(x);
    Object.defineProperty(f, "mzlabParts", { value: parts });
  }
  return files.filter(f => !taken.has(f));
}

/** runs of several files of one name: the leading file and the parts that leave the list and travel on it (`mzlabParts`): an Axima spectrum (`.raw` the counts, `.cal` the calibration), a JEOL AccuTOF run
 * (`.fft` the spectra, `.mzcal` the calibration) and a Hiden MASsoft run (`.scn`, `.exp`, `.env` on the `.dat`) @type {[RegExp, RegExp][]} */
const RUNS = [[/\.run$/i, /\.(raw|cal)$/i], [/\.ffc$/i, /\.(fft|mzcal)$/i], [/\.dat$/i, /\.(scn|exp|env)$/i]];

/** `files` without the parts of the runs in it; a run that lacks a file goes on, and its reader says so
 * @param {FileCarica[]} files @param {(f: FileCarica, stem: string) => string} keyOf */
function runParts(files, keyOf) { return RUNS.reduce((list, [lead, part]) => partsOf(list, keyOf, lead, part), files); }

/** @param {FileCarica[]} files @param {(f: FileCarica, stem: string) => string} keyOf @param {RegExp} RUN @param {RegExp} PART */
function partsOf(files, keyOf, RUN, PART) {
  const runs = new Map(), parts = new Set();
  for (const f of files) if (RUN.test(f.name) && !f.mzlabNat && !f.mzlabModulo) runs.set(keyOf(f, f.name.replace(RUN, "")), f);
  /** @type {Map<FileCarica, FileCarica[]>} */
  const of = new Map();
  for (const f of files) {
    const run = PART.test(f.name) && !f.mzlabNat && !f.mzlabModulo && runs.get(keyOf(f, f.name.replace(PART, "")));
    if (run) { of.set(run, [...(of.get(run) || []), f]); parts.add(f); }
  }
  for (const [run, list] of of) if (!run.mzlabParts) Object.defineProperty(run, "mzlabParts", { value: list });
  return files.filter(f => !parts.has(f));
}

if (typeof window !== "undefined") /** @type {any} */ (window).IMZMLPAIR = pairImzml;
