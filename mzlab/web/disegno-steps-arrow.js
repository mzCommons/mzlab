// @ts-check
// The arrow for "several steps" of a scheme: two of Ketcher's plain arrows in line, the second from the head of the first. They are found by their position, so a .ket needs nothing
// new and opens in any program, and here they behave as one object: selected, moved, stretched, erased and labelled together, each as one step of the history.
/** @typedef {{ x: number, y: number }} Point */
/** @typedef {{ mode: string, pos: Point[] }} Arrow */
const NEAR = 0.02;                                        // in bond lengths: what counts as the same point
const dist = (/** @type {Point} */ a, /** @type {Point} */ b) => Math.hypot(a.x - b.x, a.y - b.y);

/** @param {Arrow | undefined} a @param {Arrow | undefined} b @returns {boolean} b goes on from a, same direction and length */
function follows(a, b) {
  if (a?.mode !== "open-angle" || b?.mode !== "open-angle" || dist(a.pos[1], b.pos[0]) > NEAR) return false;
  const middle = { x: (a.pos[0].x + b.pos[1].x) / 2, y: (a.pos[0].y + b.pos[1].y) / 2 };
  return dist(a.pos[0], a.pos[1]) > NEAR && dist(middle, a.pos[1]) <= NEAR;
}

/** The pairs among some arrows, each arrow in one pair at most. @template K @param {[K, Arrow][]} arrows @returns {[K, K][]} */
export function stepPairs(arrows) {
  const used = new Set(), out = /** @type {[K, K][]} */ ([]);
  for (const [i, a] of arrows) for (const [j, b] of arrows) if (i !== j && !used.has(i) && !used.has(j) && follows(a, b)) { used.add(i); used.add(j); out.push([i, j]); }
  return out;
}

/** The arrows as the reader sees them: a pair is one, from the start of the first to the head of the second. @template {Arrow} A @param {A[]} arrows @returns {{ arrow: A, pos: Point[] }[]} */
export function wholeArrows(arrows) {
  const pairs = stepPairs(arrows.map(a => [a, a])), second = new Set(pairs.map(p => p[1])), next = new Map(pairs);
  return arrows.filter(a => !second.has(a)).map(a => ({ arrow: a, pos: [a.pos[0], (next.get(a) || a).pos[1]] }));
}

/** The one arrow or the one pair of a selection. @param {any} st Ketcher's struct @param {number[] | undefined} ids @returns {Point[] | null} */
export function pickedArrow(st, ids) {
  const whole = wholeArrows((ids || []).map(i => st.rxnArrows.get(i)).filter(Boolean));
  return whole.length === 1 ? whole[0].pos : null;
}

/** @param {any} st @param {number} id @returns {[number, number] | null} */
const pairOf = (st, id) => stepPairs(/** @type {[number, Arrow][]} */ ([...st.rxnArrows])).find(p => p.includes(id)) || null;

/** An arrow as it must be; without `pos` it is not there. The classes are Ketcher's own.
 * @typedef {{ id: number, pos: any[] | null, data: any, Item: any, View: any }} State */
const copy = (/** @type {any[]} */ pos) => pos.map(p => p.scaled(1));          // Ketcher moves a point in place
/** @param {any} ctab @param {number} id @param {State} [like] @returns {State} */
function read(ctab, id, like) {
  const item = ctab.molecule.rxnArrows.get(id), view = ctab.rxnArrows.get(id);
  if (!item && like) return { ...like, pos: null };
  return { id, pos: copy(item.pos), data: { mode: item.mode, height: item.height, arrowId: item.arrowId }, Item: item.constructor, View: view.constructor };
}

/** A step of Ketcher's history: puts some arrows in a state, and answers with the step back. It works on what Ketcher's own operation of the same action leaves,
 * so it runs after it, and before it on the way back. @param {State[]} states @param {number} priority @returns {any} */
const place = (states, priority) => ({
  type: "Several steps arrow", priority, data: {}, isDummy: () => false,
  perform(/** @type {any} */ ctab) {
    const st = ctab.molecule, was = states.map(s => read(ctab, s.id, s));
    for (const { id, pos, data, Item, View } of states) {
      if (!pos) { ctab.markItemRemoved(); ctab.clearVisel(ctab.rxnArrows.get(id).visel); ctab.rxnArrows.delete(id); st.rxnArrows.delete(id); continue; }
      if (!st.rxnArrows.has(id)) { const item = new Item({ ...data }); st.setRxnArrow(id, item); ctab.rxnArrows.set(id, new View(item)); }
      st.rxnArrowSetPos(id, copy(pos)); ctab.markItem("rxnArrows", id, 1);
    }
    const back = place(was, -priority);
    back._inverted = this; /** @type {any} */ (this)._inverted = back;             // Ketcher reads the pair when it tells what changed
    return back;
  },
});
const LAST = 1000;

/** The pair stretched between its two outer ends. @param {any} ctab @param {[number, number]} pair @returns {State[]} */
function halves(ctab, [a, b]) {
  const one = read(ctab, a), two = read(ctab, b), from = /** @type {any[]} */ (one.pos)[0], to = /** @type {any[]} */ (two.pos)[1], middle = from.add(to).scaled(0.5);
  return [{ ...one, pos: [from, middle] }, { ...two, pos: [middle, to] }];
}

/** Makes the pairs one object on the canvas. @param {any} ketcher */
export function joinSteps(ketcher) {
  const ed = ketcher?.editor;
  if (!ed?.findItem || ed.mzlabSteps) return;
  ed.mzlabSteps = true;
  ed.mzlabPairTool = null;                                 // the arrow tool that draws pairs
  const { selection, findItem, update } = ed;
  // the same Ketcher tool draws plain arrows: its own button (which the "Forward arrow" button presses too) goes back to them, also when that tool is already on
  ed.render.paper.canvas.ownerDocument.addEventListener("click", (/** @type {any} */ e) => { if (e.target?.closest?.('[data-testid^="reaction-arrow-"]')) ed.mzlabPairTool = null; }, true);
  let pair = /** @type {[number, number] | null} */ (null), shift = false;            // under the pointer
  ed.findItem = function (/** @type {any[]} */ ...args) {
    const item = findItem.apply(this, args), st = this.struct();
    shift = !!args[0]?.shiftKey;
    if (!(args[0]?.buttons && /move/.test(args[0].type))) pair = item?.map === "rxnArrows" ? pairOf(st, item.id) : null;       // a drag keeps the pair it began on
    if (pair && item?.map === "rxnArrows" && pair.includes(item.id) && item.ref && dist(item.ref, st.rxnArrows.get(pair[0]).pos[1]) <= NEAR) delete item.ref;       // the point where they meet is no end to pull: it moves the whole
    return item;
  };
  ed.selection = function (/** @type {any[]} */ ...args) {
    const want = args[0]?.rxnArrows;
    if (want?.length) {
      const had = this._selection?.rxnArrows || [], ids = new Set(want);
      for (const p of stepPairs(/** @type {[number, Arrow][]} */ ([...this.struct().rxnArrows]))) if (ids.has(p[0]) !== ids.has(p[1])) {
        const off = shift && p.every(i => had.includes(i));                                                    // Shift and a click on a selected arrow leave it out
        for (const i of p) if (off) ids.delete(i); else ids.add(i);
      }
      args[0] = { ...args[0], rxnArrows: [...ids] };
    }
    return selection.apply(this, args);
  };
  ed.update = function (/** @type {any} */ action, /** @type {any[]} */ ...rest) {
    const ctab = this.render.ctab, arrows = ctab.molecule.rxnArrows, add = (/** @type {State[]} */ s) => action.addOp(place(s, LAST).perform(ctab));
    if (action?.operations && !rest[0] && this.mzlabPairTool && this.mzlabPairTool === this._tool) {
      const id = action.operations.find((/** @type {any} */ o) => o.type === "Delete rxn arrow")?.data.id, one = arrows.has(id) && read(ctab, id);      // what takes back the arrow just drawn
      if (one) {
        const [from, to] = one.pos, middle = from.add(to).scaled(0.5), other = arrows.newId();
        add([{ ...one, pos: [from, middle] }, { ...one, id: other, data: { ...one.data, arrowId: undefined }, pos: [middle, to] }]);
      }
    } else if (pair && action?.operations?.length === 1 && /^(Add|Resize) rxn arrow$/.test(action.operations[0].type) && pair.includes(action.operations[0].data.id)) {      // one half pulled, or erased (what takes it back adds it)
      const here = pair.filter(i => arrows.has(i));
      if (here.length === 1) add([{ ...read(ctab, here[0]), pos: null }]);
      else if (here.length === 2 && !follows(arrows.get(pair[0]), arrows.get(pair[1]))) add(halves(ctab, pair));
    }
    return update.call(this, action, ...rest);
  };
}

/** The arrow tool just chosen draws pairs, until another tool is chosen. @param {any} ketcher */
export const drawSteps = ketcher => { ketcher.editor.mzlabPairTool = ketcher.editor._tool; };
