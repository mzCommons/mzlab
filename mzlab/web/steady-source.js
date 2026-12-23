// @ts-check
// @ts-strict
// A file of the user read while another program may write, cut or remove it (docs/agenti/readers-open.md, «A file that changes while it is read»). A failed or short read ends in the
// calm refusal `err.file.gone` with the name of the file: as plain text it would stop the engine's worker, and with it the other files of the batch. A browser refuses a File whose date
// or size changed, but not one written again with its old date: short blocks are kept as they pass and read again at the end. Used by the copy into OPFS (rust-carica.js, rust-nativo.js)
// and by the readers of a File in place (lettura-sync.js).
const PROOF = 512, KEPT = 64;

/** the refusal, as the JSON string every module throws */
export const gone = (/** @type {string} */ name) => JSON.stringify({ error_key: "err.file.gone", params: { name: name.split("/").pop() } });

const same = (/** @type {Uint8Array} */ a, /** @type {Uint8Array} */ b) => a.length === b.length && a.every((v, i) => v === b[i]);
/** the blocks of `size` bytes from `o` that stand for them: the middle and the end */
const spots = (/** @type {number} */ o, /** @type {number} */ size) => [o + Math.max(0, Math.floor((size - PROOF) / 2)), o + Math.max(0, size - PROOF)];

/** `read(offset, length)` of `blob` for a copy that goes forward: the read that reaches `end` (the end of the file, or of the last range copied) also reads the blocks kept again,
 *  before the copy takes its name. `read.steady()` asks the same later (the hash workers read the file beside the copy) @param {Blob} blob @param {string} name @param {number} end */
export function steadyReader(blob, name, end = blob.size) {
  /** @type {{ at: number, b: Uint8Array }[]} */ let kept = [];
  const raw = async (/** @type {number} */ o, /** @type {number} */ n) => {
    let b; try { b = new Uint8Array(await blob.slice(o, o + n).arrayBuffer()); } catch (e) { if (e instanceof RangeError) throw e; throw gone(name); }      // RangeError: no memory for the piece, the file is there
    if (b.length < Math.min(n, blob.size - o)) throw gone(name);
    return b;
  };
  const check = async () => { for (const k of kept) if (!same(k.b, await raw(k.at, k.b.length))) throw gone(name); };
  const read = async (/** @type {number} */ o, /** @type {number} */ n) => {
    const b = await raw(o, n);
    for (const at of spots(o, b.length)) kept.push({ at, b: b.slice(at - o, at - o + PROOF) });
    if (o + n >= end) await check();
    else if (kept.length > KEPT) kept = kept.filter((_, i) => i % 4 < 2);      // every other pair: they still cover the whole file
    return b;
  };
  return Object.assign(read, { steady: () => check().then(() => true, () => false) });
}

/** a File read in place: `read` as given, which notes a failed or short read (a reader may go on after one), and `steady()`, true when nothing was lost and the start, the middle and the end
 *  are still what they were @param {number} size @param {(o: number, n: number) => Uint8Array} raw @param {boolean} proved false: the reads alone are watched */
export function watched(size, raw, proved = true) {
  let lost = false;
  const read = (/** @type {number} */ o, /** @type {number} */ n) => {
    let b; try { b = raw(o, n); } catch (e) { lost = true; throw e; }
    if (b.length < Math.min(n, size - o)) lost = true;
    return b;
  };
  const proof = () => { try { return [0, ...spots(0, size)].map(o => read(o, Math.min(PROOF, size - o)).slice()); } catch (_) { return null; } };
  const before = proved ? proof() : null;
  return { read, lost: () => lost, steady: () => { if (lost || !before) return false; const now = proof(); return !!now && now.every((b, i) => same(b, before[i])); } };
}

/** throws the refusal of the first of `sources` (lettura-sync.js) that is not what it was when it was opened */
export function lostOf(/** @type {{ steady: () => boolean }[]} */ sources, /** @type {string[]} */ names) {
  const i = sources.findIndex(s => !s.steady());
  if (i >= 0) throw gone(names[i]);
}
