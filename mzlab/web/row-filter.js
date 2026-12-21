// @ts-strict
// The one filter rule of the lists and tables of the page: the text of a filter field against the rows the caller hands over. The rule is Rust's (`rowfilter/1`,
// crates/mzlab-core/src/textread/rowfilter.rs, route api/read with `rows`); this file only asks and keeps the last answer. ES module, imported at the first typed character.

/** @typedef {Record<string, (number | null | undefined)[]>} Columns  one value per row for each named column; the first one is the main column */

/**
 * The indexes of the rows that meet every term, or null when there is nothing to filter by. A failed request is logged and keeps every row: a filter never hides data by mistake.
 * @param {string} text @param {string[]} rows the searchable text of each row @param {Columns} [cols] @returns {Promise<Set<number> | null>}
 */
export async function filterRows(text, rows, cols = {}) {
  if (!text.trim()) return null;
  try {
    const r = await fetch("api/read", { method: "POST", body: JSON.stringify({ text, rows, cols }) }), a = await r.json();
    if (!r.ok || !Array.isArray(a.keep)) throw new Error(a.error?.message || `api/read ${r.status}`);
    return new Set(a.keep);
  } catch (e) { console.error("row filter", e); return null; }
}

/**
 * The points table under the map: hides the rows that do not meet the text, and a group line left without rows. The table is drawn again at each change of the points, the text stays in `s.flt`.
 * @param {HTMLElement} box @param {Record<string, any>} s the state of the map panel
 * @param {{ n: number, rt?: number | null, mz?: number | null, sn?: number | null, ia?: number | null, note?: string }[]} rows @param {(n: number, of: number) => string} title
 */
export function wireMapTable(box, s, rows, title) {
  const q = /** @type {HTMLInputElement} */ (box.querySelector('[data-t="q"]')), head = /** @type {HTMLElement} */ (box.querySelector("[data-n]"));
  let turn = 0;
  const run = async () => {
    const mine = ++turn, keep = await filterRows(q.value, rows.map(r => r.note || ""), { mz: rows.map(r => r.mz), rt: rows.map(r => r.rt), sn: rows.map(r => r.sn), int: rows.map(r => r.ia) });
    if (mine !== turn) return;
    /** @type {HTMLElement | null} */ let group = null;
    box.querySelectorAll("tbody tr").forEach(e => {
      const tr = /** @type {HTMLElement} */ (e);
      if (tr.dataset.i == null) { group = tr; tr.hidden = !!keep; return; }
      tr.hidden = !!keep && !keep.has(+tr.dataset.i);
      if (!tr.hidden && group) group.hidden = false;
    });
    head.textContent = title(keep ? keep.size : rows.length, rows.length);
  };
  q.oninput = () => { s.flt = q.value; run(); };
  if (q.value) run();
}
