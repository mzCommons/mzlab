// @ts-check
"use strict";
// What a measured difference of m/z may be, and which peaks of an MS1 spectrum could be companions of a selected ion (lazy: spettro.js loads it at the
// first ruler measure or the first «Related ions» request). Classic script. The whole answer is the Rust route `api/ricerca` (`mz-match/1`, `mzlab_core::search`):
// the page sends the signed Δm/z, the charge and the peaks; it only writes what comes back. Candidates and hypotheses, never an identification.
//  - SPECLOSS.line(p)     the text after the scan line: signed Δm/z of the last measure, its charge and the candidate losses with their signed ppm
//  - SPECLOSS.live(p,x0,x) the same, from a drag between two peaks (the readout of the pointer)
//  - SPECLOSS.drag(p,x0,x) a drag between two peaks is a measure
//  - SPECLOSS.related(p,m) the panel of the adducts, dimers and in-source fragments around the ion m

const LOSSU = (() => {
  const T = (/** @type {string} */ k, /** @type {Record<string, any>} */ a = {}) => I18N.t(k, a);
  /** @param {unknown} v */
  const esc = v => String(v).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] || c);
  const KIND = /** @type {Record<string, string>} */ ({ adduct: "spec.rel.kind.adduct", dimer: "spec.rel.kind.dimer", in_source_fragment: "spec.rel.kind.inSource", precursor_of_selected: "spec.rel.kind.heavier" });
  const MINUS = "\u2212";
  /** signed number with `d` decimals and a real minus @param {number} v @param {number} d */
  const sgn = (v, d) => (v < 0 ? MINUS : v > 0 ? "+" : "") + Math.abs(v).toFixed(d);
  const hrOf = (/** @type {any} */ p) => !!(p._a && p._a.hrp);
  const decOf = (/** @type {any} */ p) => (hrOf(p) ? Math.min(4, p._a.dec || 4) : 1);
  const polOf = (/** @type {any} */ p) => { const v = typeof specPol === "function" ? specPol(p) : undefined; return v === "negative" || v === -1 ? "-" : "+"; };
  const post = (/** @type {Record<string, any>} */ body) => fetch("api/ricerca", { method: "POST", body: JSON.stringify(body) }).then(r => (r.ok ? r.json() : Promise.reject(new Error(String(r.status)))));
  return { T, esc, KIND, sgn, hrOf, decOf, polOf, post };
})();
const { T, sgn, hrOf, decOf, polOf } = LOSSU, lossEsc = LOSSU.esc, lossKind = LOSSU.KIND, lossPost = LOSSU.post;

const SPECLOSS = (() => {
  /** the request of a signed difference @param {any} p @param {number} dm */
  const loss = (p, dm) => ({ x: +dm.toFixed(6), hr: hrOf(p), tol_mda: 3, tol_ppm: 5, pol: polOf(p), z: p.lossZ ?? 1 });
  const last = (/** @type {any} */ p) => (p.meas && p.meas.list.length ? p.meas.list[p.meas.list.length - 1] : null);

  /** @param {any} ans @param {boolean} hr */
  function text(ans, hr) {
    const d = hr ? 4 : 1, dm = sgn(ans.x, d), z = ans.z;
    if (z == null) return { head: T("spec.loss.dmz", { dm }) + " · " + T("spec.loss.zUnknown"), hits: [] };
    /** @type {{ id: string, text: string, amb: boolean }[]} */
    const hits = (ans.hits || []).filter((/** @type {any} */ h) => h.kind !== "contaminant").map((/** @type {any} */ h) => ({
      id: h.id, amb: !!h.ambiguous,
      text: (h.kind === "adduct" ? T("spec.loss.adduct", { id: h.id }) : (h.formula || h.id)) + (hr && h.error_ppm != null ? " " + sgn(h.error_ppm, 1) + " ppm" : "")
    }));
    return { head: T("spec.loss.dmz", { dm }) + " · z " + z, hits };
  }

  /** the HTML of the line and the title with every candidate @param {any} p */
  function html(p) {
    const q = last(p); if (!q) return { h: "", t: "" };
    const c = p._loss;
    if (!c || !c.ans) return { h: ` · <span class="sp-loss">${lossEsc(T("spec.loss.dmz", { dm: sgn(q.b - q.a, decOf(p)) }))}</span>`, t: "" };
    const r = text(c.ans, hrOf(p)), shown = r.hits.slice(0, 3).map((/** @type {any} */ x) => lossEsc(x.text)).join(", ");
    const amb = r.hits.some((/** @type {any} */ x) => x.amb) ? " " + lossEsc(T("spec.loss.ambiguous")) : "";
    const more = r.hits.length > 3 ? ` +${r.hits.length - 3}` : "";
    const tail = c.ans.z == null ? "" : r.hits.length ? ": " + shown + more + amb : ": " + lossEsc(T("spec.loss.none"));
    return { h: ` · <span class="sp-loss">${lossEsc(r.head)}${tail}</span>`, t: r.head + (r.hits.length ? " · " + r.hits.map((/** @type {any} */ x) => x.text).join(", ") : "") };
  }

  /** asks the engine for the last measure once per (measure, charge, view) and updates the line when it answers @param {any} p */
  function ensure(p) {
    const q = last(p); if (!q) return;
    const body = loss(p, q.b - q.a), key = JSON.stringify(body);
    if (p._loss && p._loss.key === key) return;
    p._loss = { key, ans: null };
    lossPost(body).then(ans => {
      if (!p._loss || p._loss.key !== key) return;            // another measure, charge or view in the meantime: this answer is stale
      p._loss.ans = ans; paint(p);
    }, () => { if (p._loss && p._loss.key === key) p._loss.err = true; });
  }
  /** rewrites the span of the line without drawing again @param {any} p */
  function paint(p) {
    const s = p.leg && p.leg.querySelector(".sp-loss"); if (!s) return;
    const r = html(p); const t = document.createElement("template"); t.innerHTML = r.h.trim();
    const n = t.content.querySelector(".sp-loss");
    if (n) { s.textContent = n.textContent; s.setAttribute("title", r.t); }
    p.leg.title = p.leg.textContent;
  }

  /** the nearest peak of the pixel `px` @param {any} p @param {number} px */
  const peakAt = (p, px) => { const s = p._a && p._a.snap && p._a.snap(px); return s ? s.m : null; };

  return {
    /** the text of the line after the scan line (empty without a measure) @param {any} p */
    line(p) {
      if (!last(p)) { p._loss = null; return ""; }
      ensure(p); const r = html(p);
      return r.t ? r.h.replace('class="sp-loss"', `class="sp-loss" title="${lossEsc(r.t)}"`) : r.h;
    },
    /** the live readout of a drag: signed Δm/z between the peaks under the two pixels, or null @param {any} p @param {number} x0 @param {number} x */
    live(p, x0, x) {
      const a = peakAt(p, x0), b = peakAt(p, x); if (a == null || b == null || a === b) return null;
      return T("spec.loss.dmz", { dm: sgn(b - a, decOf(p)) });
    },
    /** a drag between two peaks with the ruler on is one more measure; true when it was one @param {any} p @param {number} x0 @param {number} x */
    drag(p, x0, x) {
      if (!(p.rul || (p.meas && p.meas.ref != null)) || Math.abs(x - x0) <= 4) return false;
      const a = peakAt(p, x0), b = peakAt(p, x); if (a == null || b == null || a === b) return false;
      measPair(p, a, b); return true;
    },
    /** the charge used for the formulas of the measures of this spectrum (1, 2, 3 or 0 = unknown) @param {any} p @param {number} z */
    setCharge(p, z) { p.lossZ = z; p._loss = null; draw(p); },
    related: (/** @type {any} */ p, /** @type {number} */ m) => specRelated(p, m)
  };
})();

/** the panel of the related ions of the ion m (MS1 only) @param {any} p @param {number} m */
async function specRelated(p, m) {
  const old = p.el.querySelector(".sp-rel"); if (old) old.remove();
  const a = p._a, x = a && a.data && a.data[0]; if (!x || !x.d) return;
  const hr = hrOf(p), d = x.d, idx = [];
  for (let j = 0; j < d.mz.length; j++) if (d.y[j] > 0 && d.mz[j] >= m - 60 && d.mz[j] <= 2 * m + 30) idx.push(j);
  idx.sort((u, v) => d.y[v] - d.y[u]); idx.length = Math.min(idx.length, 3000);
  const body = { x: m, hr, tol_mda: 3, tol_ppm: 5, pol: polOf(p), peaks: { mz: idx.map(j => d.mz[j]), i: idx.map(j => d.y[j]) } };
  const pop = document.createElement("div"); pop.className = "sp-pop sp-rel"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", T("spec.rel.title", { mz: m.toFixed(decOf(p)) }));
  pop.innerHTML = h`<b>${T("spec.rel.title", { mz: m.toFixed(decOf(p)) })}</b><div class="sm">${T("spec.rel.note")}</div><output class="sp-rel-body" aria-live="polite">${T("spec.rel.wait")}</output>`;
  p.el.appendChild(pop); pop.style.left = "auto"; pop.style.right = "8px"; pop.style.top = "36px"; pop.style.maxWidth = "min(420px, calc(100% - 16px))";
  pop.tabIndex = -1; pop.focus({ preventScroll: true });
  const close = () => { pop.remove(); p.cv.focus({ preventScroll: true }); };
  window.CLOSABLE?.add(pop, close, p.cv);          // Escape and a click outside close it, as the other popovers
  const out = /** @type {HTMLElement} */ (pop.querySelector(".sp-rel-body"));
  /** @type {any} */ let ans;
  try { ans = await lossPost(body); } catch (_) { out.textContent = T("spec.rel.fail"); return; }
  const rel = ans.related, rows = (rel && rel.rows) || [];
  if (!rows.length) { out.textContent = T("spec.rel.none", { ref: rel ? rel.reference : "" }); return; }
  const traces = await traceEvidence(p, m, rows, hr);
  if (traces) { try { ans = await lossPost({ ...body, traces }); } catch (_) { /* the rows without time evidence stay */ } }
  const R = (ans.related && ans.related.rows) || rows;
  const dash = "\u2013", cell = (/** @type {any} */ v) => h`<td>${v}</td>`;
  const row = (/** @type {any} */ r) => h`<tr>${raw(cell(T(lossKind[r.kind] || "spec.rel.col.kind")) + cell(r.id) + cell(r.observed_mz.toFixed(decOf(p))) + cell(hr && r.error_ppm != null ? sgn(r.error_ppm, 1) : dash) +
    cell(r.rel_intensity != null ? (100 * r.rel_intensity).toFixed(r.rel_intensity < 0.1 ? 1 : 0) : dash) + cell(r.apex_diff != null ? sgn(r.apex_diff, 3) : dash) + cell(r.r != null ? r.r.toFixed(2) : dash))}</tr>`;
  out.innerHTML = h`<table class="sp-rel-t"><thead><tr><th>${T("spec.rel.col.kind")}</th><th>${T("spec.rel.col.ion")}</th><th>m/z</th><th>${hr ? "ppm" : "Δ"}</th><th>%</th><th>${T("spec.rel.col.apex")}</th><th>r</th></tr></thead><tbody>${raw(R.map(row).join(""))}</tbody></table>`;
}

/** the traces of the ion and of the candidates over the same file, for the apex difference and the shape; null when the page has no trace route or no file @param {any} p @param {number} m @param {any[]} rows @param {boolean} hr */
async function traceEvidence(p, m, rows, hr) {
  const f = p._a.data[0].f; if (!f || f.k == null || typeof getXic !== "function") return null;
  const half = (/** @type {number} */ v) => (hr ? v * (UIP.hrPpm || 5) * 1e-6 : 0.5), lv = p.level || 1;
  try {
    const sel = await getXic(f.k, +m.toFixed(5), half(m), lv);
    const ions = await Promise.all(rows.slice(0, 8).map(async r => ({ id: r.id, kind: r.kind, y: (await getXic(f.k, +r.expected_mz.toFixed(5), half(r.expected_mz), lv)).y })));
    return sel && sel.rt && sel.y ? { rt: sel.rt, sel: sel.y, ions } : null;
  } catch (_) { return null; }
}
window.SPECLOSS = SPECLOSS;
