// @ts-check
// Common polymers as a repeat unit with two open ends (disegno-open-ends.js), added beside what is drawn as one step of the history.
import { addUndoable, beside } from "./disegno-cerca.js";
import { ketcher } from "./disegno-verifica.js";

const S = Math.sqrt(3) / 2;                                // a zigzag of bonds of length 1: x counts steps of S, y halves
/** @typedef {[string, number, number]} At label, x, y */
/** @typedef {[number, number, number]} Bond first atom, second atom, type (8 = the dashed open end) */
const ZIGZAG = /** @type {At[]} */ ([["*", 0, 0], ["C", 1, 1], ["C", 2, 0], ["*", 3, 1]]), LINE = /** @type {Bond[]} */ ([[0, 1, 8], [1, 2, 1], [2, 3, 8]]);
/** a benzene ring from its first atom, already drawn as `n` @param {number} n @param {number} next @returns {Bond[]} */
const ring = (n, next) => [[n, next, 2], [next, next + 1, 1], [next + 1, next + 2, 2], [next + 2, next + 3, 1], [next + 3, next + 4, 2], [next + 4, n, 1]];
/** @type {Record<string, { atoms: At[], bonds: Bond[] }>} */
const CHAINS = {
  pe: { atoms: ZIGZAG, bonds: LINE },
  pp: { atoms: [...ZIGZAG, ["C", 2, -2]], bonds: [...LINE, [2, 4, 1]] },
  pvc: { atoms: [...ZIGZAG, ["Cl", 2, -2]], bonds: [...LINE, [2, 4, 1]] },
  ps: { atoms: [...ZIGZAG, ["C", 2, -2], ["C", 3, -3], ["C", 3, -5], ["C", 2, -6], ["C", 1, -5], ["C", 1, -3]], bonds: [...LINE, [2, 4, 1], ...ring(4, 5)] },
  pet: {
    atoms: [["*", 0, 0], ["O", 1, 1], ["C", 2, 0], ["C", 3, 1], ["O", 4, 0], ["C", 5, 1], ["O", 5, 3], ["C", 6, 0], ["C", 7, 1], ["C", 8, 0], ["C", 8, -2], ["C", 7, -3], ["C", 6, -2], ["C", 9, -3], ["O", 9, -5], ["*", 10, -2]],
    bonds: [[0, 1, 8], [1, 2, 1], [2, 3, 1], [3, 4, 1], [4, 5, 1], [5, 6, 2], [5, 7, 1], ...ring(7, 8), [10, 13, 1], [13, 14, 2], [13, 15, 8]],
  },
};

/** The .ket of a chain. @param {string} name */
export function chainKet(name) {
  const { atoms, bonds } = CHAINS[name];
  return JSON.stringify({ ket_version: "2.0.0", root: { nodes: [{ $ref: "mol0" }] }, mol0: { type: "molecule",
    atoms: atoms.map(([label, x, y]) => ({ label, location: [x * S, y / 2, 0] })), bonds: bonds.map(([a, b, type]) => ({ type, atoms: [a, b] })) } });
}

/** @param {string} name a key of CHAINS */
export async function addChain(name) {
  const K = await ketcher();
  await addUndoable(K, chainKet(name), beside(K.editor.struct()));
  /** @type {any} */ (window).TPDraw.fit();                  // Ketcher moves the zoom after a paste
}
