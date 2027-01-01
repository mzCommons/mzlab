// api/meta -> api/session (lr.js): the role, subtype and time confirmation the page sends stay on the items of the engine session; argv[2] = mzlab/web.
import assert from "assert";
import path from "path";
import { pathToFileURL } from "url";
Object.assign(globalThis, { window: globalThis, dispatchEvent: () => true, CustomEvent: globalThis.CustomEvent ?? class {} });
const { createLr } = await import(pathToFileURL(path.join(process.argv[2], "lr.js")).href);

const name = "a.mzML";
const rb = {
  noteExplore() {}, noteNew() {}, noteOrder() {},
  async rpc(m) {
    if (m.op === "lr_boot") return { info: JSON.stringify([{ name }]) };
    if (m.op === "lr_entry") return { info: JSON.stringify({ name }) };
    if (m.op === "lr_index") return { info: '{"missing":0}' };
    if (m.op === "lr_methods") return { info: "[]" };
    if (m.op === "lr_items") return { info: JSON.stringify([{ hr: false, info: { file: m.name, label: "a", type: "sample", time: null } }]) };
    return { info: "{}" };
  },
};
const lr = createLr({ rb });
await lr.boot(false);
const call = async (method, url, body) => {
  const r = await lr.handle(method, url, body ? { body: JSON.stringify(body) } : {});
  assert.equal(r.status, 200, r.text);
  return JSON.parse(r.text);
};
const item = async () => (await call("GET", "/api/session")).session[0];

await call("POST", "/api/explore", { samples: [{ file: name }] });
await call("POST", "/api/meta", { files: [{ file: name, type: "blank", role: "dark", sub: "solvent", tconf: false, time: -30 }] });
assert.deepEqual(await item(), { file: name, label: "a", type: "blank", time: -30, role: "dark", sub: "solvent", tconf: false });
// a row without these fields leaves them as they are
await call("POST", "/api/meta", { files: [{ file: name, conc: 5 }] });
const after = await item();
assert.deepEqual([after.role, after.sub, after.tconf, after.conc], ["dark", "solvent", false, 5]);
console.log("ok");
