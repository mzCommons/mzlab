// @ts-strict
// @ts-check
// Scratch-file accessors of one index build (idx-worker.js): put/get over a sync access handle. get reuses one read buffer, grown on demand:
// the builder copies the bytes out before its next call. put writes at once: its bytes are a view of the builder's memory, valid during the call only.
// `room`: the bytes the browser had free when the build began (0 = not known); `read()`: the share of the file read; `copied`: the page holds a copy it can give back (rust-sul-posto.js).
// A build that cannot fit stops as soon as that is known, not at the last byte: minutes for a file of several GB.
export function makeSpill(/** @type {any} */ sh, /** @type {(off: number, n: number) => void} */ onFull, /** @type {(h: any, data: Uint8Array, off: number) => number} */ writeFull,
  /** @type {{ room: number, read: () => number, copied: boolean, least: number }} */ { room, read, copied, least } = { room: 0, read: () => 0, copied: false, least: 2 }) {
  let buf = new Uint8Array(0), written = 0, back = 0;
  const seen = new Set();
  return {
    /** how far the rounds have got, 0..1: the bytes read back at least once over the bytes written. A dense range of m/z is read again by each of its
     * rounds: counting every read said 1 half way (2.5 GB: the bar stood at 99 % for 40 s). */
    share: () => written ? Math.min(1, back / written) : 0,
    /** the room the whole build takes, from what it wrote with `part` (0..1) of the file read: a peak is as big in the index as here (12 bytes, or 20 with 64-bit values) */
    need: (/** @type {number} */ part) => written / Math.max(part, 0.01) * 2,
    bytes: () => written,
    put: (/** @type {number} */ off, /** @type {Uint8Array} */ data) => {
      written += data.length;
      // `least` times what is written here is sure; the share of the file read tells the rest, near enough to give back the copy (the file is then read in place) but not to refuse a file
      const part = read(), over = room > 0 && (written * least > room || copied && part >= 0.15 && written / part * 2 > room);
      if (over || writeFull(sh, data, off) < data.length) { onFull(off, data.length); throw new Error("storage full"); }
    },
    get: (/** @type {number} */ off, /** @type {number} */ n) => { if (!seen.has(off)) { seen.add(off); back += n; } if (buf.length < n) buf = new Uint8Array(n); const b = buf.subarray(0, n); if (sh.read(b, { at: off }) < n) { onFull(off, n); throw new Error("spill read"); } return b; },      // short: the browser dropped a write it took (no room): the build ends as error.quota
  };
}
