// @ts-check
// The MSP editor command of the library worker, loaded when it is first asked: one `MspEditor` (mzlab-lib-wasm, `mzlab_lib::mspedit`, also `mzlab-cli lib edit`) holds the file open between two
// choices of the user. The page sends the file with every request, so a worker that was restarted opens it again. `h` holds the worker's own helpers.

let /** @type {{ id: number, ed: any } | null} */ open = null;

/** @param {any} m the message: `file`, its `id`, `plan` (msp-edit/1), `text` for the library too; no file closes the editor @param {any} h the worker's helpers */
export async function runEdit(m, h) {
  if (!m.file || open?.id !== m.id) { open?.ed.free(); open = null; }
  if (!m.file) return {};
  const w = await h.wasm(); if (!w) throw h.needWasm();
  if (!open) open = { id: m.id, ed: new w.MspEditor(m.file.name, new Uint8Array(await m.file.arrayBuffer())) };
  const doc = open.ed.run(m.plan);
  return m.text ? { doc, blob: new Blob([open.ed.text()], { type: "text/plain" }) } : { doc };
}
