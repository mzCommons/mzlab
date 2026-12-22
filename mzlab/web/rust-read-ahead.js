// @ts-strict
// Read-ahead of rust-worker.js: the engine asks for each <spectrum> of an mzML, and for each short row of an index, on its own, and every read is a round trip to the
// browser process that costs more than the work on a small piece. A run of near reads is served from one window; a single read, a far jump and a large piece are read as
// asked. An index is read in several runs at once (its columns are interleaved): `runs` of them are followed. The bytes the engine gets are the same.
const WINDOW = 1 << 18, FIRST = 1 << 15, GAP = 1 << 16, COLUMNS = 6;
const NONE = new Uint8Array(0);
/** @typedef {{ last: number, step: number, at: number, win: Uint8Array }} Run */

/** the readers that hold a window now @type {Set<Run[]>} */ const held = new Set();
/** Lets every window go: the worker calls it at the end of a request, so an index that stays open keeps none and a file that changes is read again. */
export function closeWindows() { for (const runs of held) runs.length = 0; held.clear(); }

/** @param {(offset: number, length: number) => Uint8Array} read @param {number} size bytes of the file @param {number} [span] bytes of the largest window
 * @param {{ runs?: number, first?: number, gap?: number, own?: boolean }} [o] `runs` followed at once; `first`: the first window of a run, doubled each time up to `span`; `gap`: bytes left out between two reads of a run; `own`: `read` answers a buffer it uses again, so a window is a copy
 * @returns {(offset: number, length: number) => Uint8Array} */
export function readAhead(read, size, span = WINDOW, { runs: most = 1, first = span, gap = span, own = false } = {}) {
  /** the last used first @type {Run[]} */ const runs = [];
  return (offset, length) => {
    const end = offset + length;
    let i = runs.findIndex(r => offset >= r.at && end <= r.at + r.win.length);
    const hit = i >= 0;
    if (!hit) i = runs.findIndex(r => offset >= r.last && offset - r.last < gap);      // the first read, a step back and a jump say nothing about the next one
    const run = i < 0 ? { last: 0, step: first, at: 0, win: NONE } : runs[i];
    if (i > 0) runs.splice(i, 1);
    if (i) { runs.unshift(run); if (runs.length > most) runs.pop(); }
    run.last = end;
    if (hit) return run.win.subarray(offset - run.at, end - run.at);
    if (i < 0 || length > span / 2 || end > size) return read(offset, length);
    const w = read(offset, Math.min(Math.max(run.step, length), size - offset));
    if (w.length < length) return w;                                     // the engine refuses a short read, as without the window
    run.at = offset; run.win = own ? w.slice() : w; run.step = Math.min(span, run.step * 2); held.add(runs);
    return run.win.subarray(0, length);
  };
}

/** The reader of an .mzidx. @param {(offset: number, length: number) => Uint8Array} read @param {number} size */
export const readIndex = (read, size) => readAhead(read, size, WINDOW, { runs: COLUMNS, first: FIRST, gap: GAP, own: true });
