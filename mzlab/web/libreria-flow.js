// @ts-check
// The Libraries worker's part of the Flow match over the installed libraries (FLOW-LIBSET): which `.mzlib` files a match searches in an ion mode, and their bytes. The choice is the
// engine's (`flow_installed_choose`, the rule `mzlab-cli lib manifest --pol` applies); here the worker only tells it what is installed. `h` holds the worker's own helpers.

/** the name of the file a match reads, the one `flow run` and `lib manifest` are given: the package itself, or the index of a source (`blobPath`); a library outside the folder has only its title
 * @param {any} i */
const fileOf = i => { const own = i.id.startsWith("f:") ? i.id.slice(2) : String(i.name).replace(/[\\/:]/g, "_"); return /\.mzlib$/i.test(own) ? own : own + ".mzlib"; };

/** what the file of a library says of itself (technique, polarities, version): the inventory of the folder does not know the first, and for a package put there by hand none of them
 * @param {any} i @param {any} h */
const offerOf = async (i, h) => {
  const own = JSON.parse((await h.wlib(i.id)).info()), pol = own.pol || {};
  return { id: i.id, name: fileOf(i), version: own.version || i.version || "", tech: own.tech || "", pos: pol.pos || 0, neg: pol.neg || 0 };
};

/** the SHA-256 and the size of the file a match reads (for a source, its index: not the hash of the source its entry states), what `flow run` and the app check @type {Map<string, string>} */
const HASHES = new Map();
/** @param {string} id @param {any} h */
const hashOf = async (id, h) => {
  const file = await h.mzlibBlob(id), key = [id, file.size, file.lastModified].join("|");
  if (!HASHES.has(key) || !file.lastModified) HASHES.set(key, await h.sha256Of(file));
  return { sha256: HASHES.get(key), bytes: file.size };
};

/** @param {any} m the message (pol: pos or neg) @param {any} h the worker's helpers */
export async function chooseInstalled(m, h) {
  const w = await h.wasm(); if (!w) throw h.needWasm();
  const offers = [];
  for (const i of (await h.everyLibrary()).filter(h.isW)) offers.push(await offerOf(i, h));
  const doc = JSON.parse(w.flow_installed_choose(JSON.stringify(offers), m.pol));
  for (const l of doc.libraries) Object.assign(l, await hashOf(l.id, h));
  return { text: JSON.stringify(doc) };
}

/** @param {any} m the message (id of an installed library) @param {any} h the worker's helpers */
export async function bytesOf(m, h) { const file = await h.mzlibBlob(m.id); return { bytes: await file.slice(0, file.size).arrayBuffer() }; }

/** `m.what` is `libs` (which installed libraries, by `m.pol`) or `bytes` (the bytes of the library `m.id`) @param {any} m @param {any} h @returns {Promise<any>} */
export const run = (m, h) => (m.what === "bytes" ? bytesOf(m, h) : chooseInstalled(m, h));
