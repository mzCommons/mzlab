// @ts-strict
// @ts-check
// Scratch-file accessors of one index build (idx-worker.js): put/get over a sync access handle. get reuses one read buffer, grown on demand:
// the builder copies the bytes out before its next call. put writes at once: its bytes are a view of the builder's memory, valid during the call only.
export function makeSpill(/** @type {any} */ sh, /** @type {(off: number, n: number) => void} */ onFull, /** @type {(h: any, data: Uint8Array, off: number) => number} */ writeFull) {
  let buf = new Uint8Array(0), written = 0, back = 0;
  const seen = new Set();
  return {
    /** how far the rounds have got, 0..1: the bytes read back at least once over the bytes written. A dense range of m/z is read again by each of its
     * rounds: counting every read said 1 half way (2.5 GB: the bar stood at 99 % for 40 s). */
    share: () => written ? Math.min(1, back / written) : 0,
    /** the room the whole build takes, from what it wrote with `read` (0..1) of the file read: a peak is 12 bytes here and 20 in the index */
    need: (/** @type {number} */ read) => written / Math.max(read, 0.01) * 8 / 3,
    bytes: () => written,
    put: (/** @type {number} */ off, /** @type {Uint8Array} */ data) => { written += data.length; if (writeFull(sh, data, off) < data.length) { onFull(off, data.length); throw new Error("storage full"); } },
    get: (/** @type {number} */ off, /** @type {number} */ n) => { if (!seen.has(off)) { seen.add(off); back += n; } if (buf.length < n) buf = new Uint8Array(n); const b = buf.subarray(0, n); if (sh.read(b, { at: off }) < n) { onFull(off, n); throw new Error("spill read"); } return b; },      // short: the browser dropped a write it took (no room): the build ends as error.quota
  };
}
