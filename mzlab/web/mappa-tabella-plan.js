// @ts-check
// The plan of the «Feature table» of the map as it is saved (module, loaded on the first press of «Plan»): the inputs take the names of what the user has on disk. In the page a sample of a
// maker's file is `SAMPLE.mzML`, a copy that exists only here; `mzlab-cli flow run --in FOLDER` looks for `NAME.wiff@ID`, `NAME.raw` or `NAME.d`. An mzML keeps its name.

/** the dataset and the sample behind a file of the list: kept by nativo.js while the page is open, read from the stub in the browser storage after a reload (rust-nativo.js); null for an ordinary file
 * @param {string} name @returns {Promise<{ members: { name: string }[], id: number } | null>} */
async function behind(name) {
  const known = typeof CONV !== "undefined" ? CONV.meta.get(name) : null;
  if (known) return known;
  try {
    let d = await navigator.storage.getDirectory();
    for (const p of ["mzlab", "files"]) d = await d.getDirectoryHandle(p);
    const f = await (await d.getFileHandle(name)).getFile(), j = f.size < 65536 ? JSON.parse(await f.text()) : null;
    return j && j.mzlab === "mzlab/nat1" ? j : null;
  } catch (_) { return null; }      // no stub: an mzML, or the app (no browser storage)
}

/** the name `flow run` finds the file by. A data-dependent file is listed as its MS1 part, «NAME#MS1»; `flow run` takes NAME and reads its MS1 scans. Other parts keep their suffix, so `flow run` refuses them. @param {string} name */
export async function onDisk(name) {
  const whole = name.replace(/#MS1$/, ""), m = await behind(whole), first = m && m.members[0];
  if (!m || !first) return whole;
  const file = first.name.split("/")[0];      // the members of a folder are named from the folder
  return /\.wiff2?$/i.test(file) || m.id > 1 ? `${file}@${m.id}` : file;
}

/** the text of the plan with those names, in the inputs and in every reference to them @param {any} F Flow @param {any} plan */
export async function planText(F, plan) {
  const copy = JSON.parse(JSON.stringify(plan)), names = new Map();
  for (const i of copy.inputs) {
    if (i.type !== "mzml") continue;
    const to = await onDisk(i.name);
    if (to === i.name) continue;
    names.set("file:" + i.name, "file:" + to); i.name = to;
    if (!/\.mzml(\.gz)?$/i.test(to)) i.type = "raw";
  }
  const swap = (/** @type {any} */ r) => names.get(r) || r;
  for (const s of copy.steps) for (const [port, v] of Object.entries(s.in || {})) s.in[port] = Array.isArray(v) ? v.map(swap) : swap(v);
  return F.exportText(copy);
}
