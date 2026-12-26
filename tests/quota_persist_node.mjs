// quota-lotto.js askMore: a batch that may not fit asks the browser to keep more (Firefox: 10 GB until the user says yes), with a notice while it waits, and never for ever.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const GB = 2 ** 30, notes = [], waits = [];
let asked = 0, granted = false, answer = async () => { granted = true; return true; };
const storage = { estimate: async () => ({ quota: (granted ? 100 : 10) * GB, usage: 0 }), persisted: async () => granted, persist: () => { asked++; return answer(); } };
Object.assign(globalThis, {
  window: globalThis, NATIVO: { size: f => f.size }, isMethodFile: () => false, fileKind: () => null, CartCarica: { byproduct: () => false }, MZLAB_NOTE: k => notes.push(k),
  // the clock of the page: the long wait ends at once
  setTimeout: (f, ms) => { waits.push(ms); setImmediate(() => setImmediate(f)); return 0; },
});
Object.defineProperty(globalThis, "navigator", { value: { storage }, configurable: true });
const archive = await import(new URL("../mzlab/web/archivio.js", import.meta.url).href);
new Function("archive", fs.readFileSync(path.join(root, "mzlab/web/quota-lotto.js"), "utf8").replace('import("./archivio.js")', "archive")).call(globalThis, archive);
const prima = globalThis.QUOTALOTTO.prima, file = gb => ({ name: "a.mzXML", size: gb * GB }), rep = () => ({ quota: null });

// a batch with room to spare asks nothing
assert.equal((await prima([file(1)], rep())).length, 1);
assert.equal(asked, 0);
// a large one asks; a browser that answers at once shows no notice
assert.equal((await prima([file(5)], rep())).length, 1);
assert.deepEqual([asked, notes.length], [1, 0]);
// already granted: no second question
await prima([file(50)], rep());
assert.equal(asked, 1);
// no answer: the notice, the wait, then the loading goes on with the room there is
granted = false; answer = () => new Promise(() => {}); waits.length = 0;
assert.equal((await prima([file(5)], rep())).length, 1);
assert.deepEqual([asked, notes, waits.length, waits[1] <= 30000], [2, ["load.quota.browserAsks"], 2, true]);
// a browser without persist, or one that throws, loads as before
answer = () => { throw new Error("no"); };
assert.equal((await prima([file(5)], rep())).length, 1);
delete storage.persist;
assert.equal((await prima([file(5)], rep())).length, 1);

// archivio.js quotaError: the room left counts what the refused write already held, and it was «0 MB left» for a file that had filled half of the disk
{
  storage.estimate = async () => ({ quota: 3 * GB, usage: 3 * GB - (3 << 20) });
  const { quotaError } = archive;
  const told = async (...a) => JSON.parse(await quotaError(...a));
  assert.deepEqual(await told(17 << 20), { error_key: "error.quota", params: { serve_mb: 17, libero_mb: 3 } });
  assert.deepEqual(await told(17 << 20, 9 << 20), { error_key: "error.quota", params: { serve_mb: 17, libero_mb: 12 } });
}
