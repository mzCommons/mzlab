// @ts-check
// Isolation status of the precursor in «What is it?»: one chip from the engine's checks (api/rawchecks), the same answer as the Libraries tab.
// A guide only: it never changes a search, a score or a level. A file without the numbers shows «unknown», not «pure».
import { ask, betterQuery, purityHtml } from "./ident-controlli.js";

/** What the checks say, as a plain record for the saved annotation; every field is null when the file does not tell. @param {any} c */
export function isolationOf(c) {
  const known = !!c && c.purity != null && c.n_purity > 0;
  return known
    ? { isolationShare: c.purity, isolationScans: c.n_purity, isolationChimeric: c.n_chimeric ?? null, isolationWindowAssumed: c.window_assumed ?? null }
    : { isolationShare: null, isolationScans: null, isolationChimeric: null, isolationWindowAssumed: null };
}

/** The chip: the share on the precursor when known (amber under 80 %), «Isolation unknown» otherwise. @param {any} c */
export function isolationHtml(c) {
  return isolationOf(c).isolationShare != null || c?.isolated?.isotope ? purityHtml(c, "lw-iso-chip") : h`<span class="chip" id="lw-iso-chip" title="${I18N.t("lw.iso.unknownTip")}">${I18N.t("lw.iso.unknown")}</span>`;
}

/** Asks for the isolation of the precursor of the window `V` (memoised by the engine route) and fills `#lw-iso`; `V.st.iso` keeps the record for the annotation. @param {any} V */
export function mountIsolation(V) {
  const { q, d, st, L } = V, slot = d.querySelector("#lw-iso");
  if (!slot) return;
  const prec = st.prec > 0 ? st.prec : q.prec, tok = st.isoTok = (st.isoTok || 0) + 1;
  st.iso = isolationOf(null); slot.innerHTML = "";
  ask({ f: q.f, prec, rt: q.rt, isolation: q.isolation }, !!(L.profOf(q.f) || {}).hr).then(c => {
    if (tok !== st.isoTok || !slot.isConnected) return;   // a newer question, or another use of the shared window
    st.iso = isolationOf(c); slot.innerHTML = isolationHtml(c);
    const b = /** @type {HTMLButtonElement | null} */ (slot.querySelector("[data-better]"));
    if (b) b.onclick = () => openBetter(V, Number(b.dataset.better));
  });
}

/** Opens the scan of the same peak that isolated M: the MS2 panel moves to it, and the window compares it. @param {any} V @param {number} sid */
async function openBetter(V, sid) {
  const { q, ctx } = V, better = await betterQuery(q, sid).catch(() => null);
  if (!better) return V.msg(I18N.t("lib.all.cantOpen"));
  const moved = ctx.p && await /** @type {any} */ (window).DDA.selectMs2(ctx.p, sid, { zoom: false });
  if (!V.d.open) return;
  V.open(better, { ...ctx, p: moved ? ctx.p : undefined, k: ctx.k ?? q.f.k, charge: better.charge, nScans: undefined, show: ctx.show });
  V.d.querySelector("#lw-go")?.focus();
}
