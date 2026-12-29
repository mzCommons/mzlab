// Desktop app: files the page reads itself and that are no sample. A spectral library goes to the Libraries, a Thermo sequence (.sld) to the Sequence window, as on the site
// (drop-unico.js, drop-biblioteca.js). The app holds stubs of files on the disk, so the bytes are fetched here. Page only, loaded by desktop-shim.js (copied by prepare.py).

/** the names worth a look; a file inside a dropped folder («folder/name») comes with its folder, as on the site */
const maybe = (/** @type {File & { err?: string, mzlabZipError?: string }} */ f) => (/\.sld$/i.test(f.name) || /\.(msp|msl|mgf|jsonl|ndjson|json|txt|mzlib)$/i.test(f.name) && !f.name.includes("/")) && !f.err && !f.mzlabZipError;

/** @param {any[]} files the stubs @param {(stub: any, len?: number) => Promise<Response>} bytesOf @param {(f: any) => any} toFile @returns {Promise<any[]>} the files left for the data list */
export async function take(files, bytesOf, toFile) {
  if (!files.some(maybe)) return files;
  const W = /** @type {any} */ (window), load = W.loadScript, libs = [], sequences = [], rest = [];
  for (const f of files) {
    if (!maybe(f)) { rest.push(f); continue; }
    const sld = /\.sld$/i.test(f.name);
    if (!sld) {
      // the site's own rule on the name and the first 4 kB (a .json or a .txt is a library by its content)
      if (!W.DROPLIB) await load("drop-biblioteca.js");
      const head = /\.(json|txt)$/i.test(f.name) ? await bytesOf(f, 4096) : null;
      if (!await W.DROPLIB.isLibrary(new File(head && head.ok ? [await head.blob()] : [], f.name))) { rest.push(f); continue; }
    }
    const r = await bytesOf(f);
    if (r.ok) (sld ? sequences : libs).push(new File([await r.blob()], f.name.slice(f.name.lastIndexOf("/") + 1)));
    else rest.push(toFile({ id: 0, name: f.name, size: 0, err: await r.text() }));      // moved or not readable: the page says so
  }
  // not awaited: the data files dropped with them open meanwhile
  if (sequences.length) W.SEQUENCES.give(sequences, sequences.length === files.length);      // alone it opens, with runs it waits behind «Sequence»
  if (libs.length) W.DROPLIB.add(libs);
  return rest;
}
