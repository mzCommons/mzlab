// @ts-strict
// Read-ahead for one request of rust-worker.js that walks the scans of a file (a block of MS2, the parents of a DDA run, a mean of scans): the engine asks for each
// <spectrum> on its own, and every FileReaderSync is a round trip to the browser process that costs more than decoding a small spectrum. From the second near read on,
// the bytes come from one window; a single scan, a far jump and a large spectrum are read as asked. The bytes the engine gets are the same.
const WINDOW = 1 << 18;

/** @param {(offset: number, length: number) => Uint8Array} read @param {number} size bytes of the file @param {number} [span] bytes of the window
 * @returns {(offset: number, length: number) => Uint8Array} */
export function readAhead(read, size, span = WINDOW) {
  let at = 0, last = -1, /** @type {Uint8Array} */ win = new Uint8Array(0);
  return (offset, length) => {
    const near = last >= 0 && offset >= last && offset - last < span;    // the first read, a step back and a jump say nothing about the next one
    last = offset + length;
    if (offset >= at && last <= at + win.length) return win.subarray(offset - at, last - at);
    if (!near || length > span / 2 || last > size) return read(offset, length);
    const w = read(offset, Math.min(span, size - offset));
    if (w.length < length) return w;                                     // the engine refuses a short read, as without the window
    at = offset; win = w;
    return w.subarray(0, length);
  };
}
