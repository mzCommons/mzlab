// @ts-check
// The structures a product can have, off the UI thread: a large molecule takes a good part of a second. The module is the one of Draw (`molkit`), the answer `tp-structures/1`.
//   { id, request }    answers { id, text } or { id, error }
const kit = import(new URL("../../draw-kit.js", self.location.href).href).then(mod => mod.molkit());

self.onmessage = async ({ data }) => {
  try { self.postMessage({ id: data.id, text: (await kit).tp_structures(data.request) }); }
  catch (e) { self.postMessage({ id: data.id, error: String(/** @type {any} */ (e)?.message ?? e) }); }
};
