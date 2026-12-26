// @ts-strict
// «Injection spectrum» on a flow injection run: the engine finds the plugs in the total ion current (`api/injections`, the rows of `mzlab-cli spectrum injections`);
// the one nearest to the click is selected on the chromatogram and its mean spectrum opens, minus the stretch of the stream the engine names (editable in the header of the panel).

/** @typedef {{ n: number, span: [number, number], window: [number, number], background: [number, number] | null }} Plug */
const G = /** @type {any} */ (globalThis);

/** The plug that holds the time `x`, or the nearest one. @param {Plug[]} list @param {number} x */
export function nearest(list, x) {
  const far = (/** @type {Plug} */ p) => Math.max(p.span[0] - x, x - p.span[1], 0);
  return list.reduce((/** @type {Plug | null} */ a, p) => (!a || far(p) < far(a) ? p : a), null);
}

/** @param {any} p the chromatogram panel @param {number} x the time of the click (min) */
export async function open(p, x) {
  const k = G.nearestFile(p, x), r = await fetch(`api/injections?k=${k}&level=1`), a = r.ok ? await r.json() : null;
  const hit = a && nearest(a.injections, x);
  if (!hit) { G.toast(I18N.t("ctx.chrom.injection.none")); return null; }
  p.sel = hit.window; G.draw(p);
  const b = hit.background;
  return G.newSpec(p, ...hit.window, k, p.id, b ? { bg: "w", bw0: b[0], bw1: b[1] } : {});
}
