// @ts-strict
// An imaging mzML is two files: the `.imzML` with the text and the `.ibd` with every spectrum (docs/agenti/imzml.md). shell.js upload0 loads this module when a batch holds one of them: the `.ibd` leaves the list
// and travels on its `.imzML` (`mzlabIbd`), so the pair is one sample of two members (nativo.js `members`). Same rule as crates/mzlab-lettori/src/pair.rs: same folder, same name, any case. Run by node in tests/test_imzml_pair.py.

const HALF = /\.(imzml|ibd)$/i;

/** the pairs of `files` as one file each, in the order of the list, and the names of the halves that came alone
 * @param {FileCarica[]} files @param {(f: FileCarica, stem: string) => string} keyOf the folder and the name without the extension (CartCarica.pairKey)
 * @returns {{ files: FileCarica[], alone: string[] }} */
export function pairImzml(files, keyOf) {
  /** @type {Map<string, FileCarica[]>} */
  const data = new Map(), stem = (/** @type {FileCarica} */ f) => keyOf(f, f.name.replace(HALF, ""));
  for (const f of files) if (/\.ibd$/i.test(f.name)) data.set(stem(f), [...(data.get(stem(f)) || []), f]);
  const out = [], alone = [];
  for (const f of files) {
    if (/\.ibd$/i.test(f.name)) continue;
    if (!/\.imzml$/i.test(f.name) || f.mzlabNat || f.mzlabModulo || f.mzlabIbd) { out.push(f); continue; }
    const ibd = data.get(stem(f))?.shift();
    if (!ibd) { alone.push(f.name); continue; }
    Object.defineProperty(f, "mzlabIbd", { value: ibd });
    out.push(f);
  }
  for (const rest of data.values()) alone.push(...rest.map(f => f.name));
  return { files: out, alone };
}

if (typeof window !== "undefined") /** @type {any} */ (window).IMZMLPAIR = pairImzml;
