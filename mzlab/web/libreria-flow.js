// @ts-check
// The Libraries worker's part of the Flow match over the installed libraries (FLOW-LIBSET): which `.mzlib` files a match searches in an ion mode, and their bytes. The choice is the
// engine's (`flow_installed_choose`, the rule `mzlab-cli lib manifest --pol` applies); here the worker only tells it what is installed. `h` holds the worker's own helpers.

/** @param {any} m the message (pol: pos or neg) @param {any} h the worker's helpers */
export async function chooseInstalled(m, h) {
  const w = await h.wasm(); if (!w) throw h.needWasm();
  const offers = (await h.everyLibrary()).filter(h.isW).map((/** @type {any} */ i) => ({ id: i.id, name: i.name, version: i.version || "", sha256: i.sha256 || "", tech: i.tech || "", pos: i.pos || 0, neg: i.neg || 0 }));
  return { text: w.flow_installed_choose(JSON.stringify(offers), m.pol) };
}

/** @param {any} m the message (id of an installed library) @param {any} h the worker's helpers */
export async function bytesOf(m, h) { return { bytes: await (await h.mzlibBlob(m.id)).arrayBuffer() }; }

/** `m.what` is `libs` (which installed libraries, by `m.pol`) or `bytes` (the bytes of the library `m.id`) @param {any} m @param {any} h @returns {Promise<any>} */
export const run = (m, h) => (m.what === "bytes" ? bytesOf(m, h) : chooseInstalled(m, h));
