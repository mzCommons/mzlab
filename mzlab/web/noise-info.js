// @ts-nocheck
// The noise region of an integration (the stretch S/N is measured on): what it holds, shown on the chart and after a pick. The numbers are the engine's
// (`noise` column group of the manual-integration table, mzlab_core::manint_noise: usable scans, SD about the fitted line, flags): the page only shows them
// (NZFACTS, filled by integrazioni-manuali.js), the same on the site, in the app and in `peak table --columns noise`. A new pick belongs to its own record
// (`it.nz = { z, scope: "file" }`); the legacy pick of a trace (`p.noise[ion]`) keeps working, and «every file of the trace» is a menu entry.
// Classic script, loaded by grafici.js (drawing a zone) and eventi.js (a pick) on first use.
const nzT = (k, p) => I18N.t(k, p);
const nzFmt = (v) => (Math.abs(v) >= 1e4 || (v !== 0 && Math.abs(v) < 0.01) ? v.toExponential(2) : String(+v.toPrecision(3)));
/** The facts of the engine by panel, then record id (filled when a table is computed); each carries the region it describes, so a fact never outlives its region. */
const NZFACTS = new WeakMap();
const nzSame = (a, b) => !!a && !!b && Math.abs(Math.min(a[0], a[1]) - Math.min(b[0], b[1])) < 1e-6 && Math.abs(Math.max(a[0], a[1]) - Math.max(b[0], b[1])) < 1e-6;
/** The fact for this record, only while it describes the region the record has now. */
const nzFact = (p, it) => { const f = NZFACTS.get(p)?.get(it.id); return f && nzSame(f.z, nzZone(p, it)) ? f : null; };
const nzDrop = (p, id) => NZFACTS.get(p)?.delete(id);
/** Stores a fact; true when it differs from the one held. */
const nzSet = (p, it, f) => { const m = NZFACTS.get(p) || NZFACTS.set(p, new Map()).get(p), g = { ...f, z: nzZone(p, it) }, old = m.get(it.id); m.set(it.id, g); return JSON.stringify(old) !== JSON.stringify(g); };
/** Forgets the facts of the panel's records that are not in `ids`; true when something went. */
const nzKeep = (p, ids) => { const m = NZFACTS.get(p); let gone = false; if (m) for (const id of [...m.keys()]) if (!ids.has(id)) { m.delete(id); gone = true; } return gone; };
const nzUnit = (p) => (p.kind === "pda" ? "mAU" : p.type !== "chrom" ? "cps" : "");   // the axis unit of the trace; none named for an analog trace
const nzScope = (it) => (it.nz ? it.nz.scope : "trace");   // a record without its own pick has the legacy trace region
const nzZone = (p, it) => (it.nz && it.nz.z) || (typeof noiseZone === "function" ? noiseZone(p, it) : (p.noise && p.noise[it.ion]) || it.noise) || null;   // picchi.js noiseZone: a follower of a file-scoped region has none
/** The words the engine's `noise_flag` uses, as texts. */
const nzFlagText = (w) => ({ few_scans: nzT("noise.w.few", { min: 5 }), constant: nzT("noise.w.flat"), nonfinite: nzT("noise.w.nonfinite"), spike: nzT("noise.w.spike"), gaps: nzT("noise.w.gaps") }[w] || w);

/** One line: interval, scans, scope, SD with units and the warnings; without the engine's answer yet only interval and scope. */
function nzLine(p, it) {
  const z = nzZone(p, it); if (!z) return "";
  const lo = Math.min(z[0], z[1]), hi = Math.max(z[0], z[1]), f = nzFact(p, it), sc = nzScope(it) === "trace" ? nzT("noise.scope.trace") : nzT("noise.scope.file");
  if (!f) return nzT("noise.pending", { a: nzFmt(lo), b: nzFmt(hi), scope: sc });
  const val = f.sd == null ? nzT("noise.undef") : nzT("noise.sd", { v: nzFmt(f.sd), u: nzUnit(p) }).trim();
  return [nzT("noise.line", { a: nzFmt(lo), b: nzFmt(hi), n: f.n, scope: sc }), val, ...f.flags.map(nzFlagText)].join(" · ");
}

/** The shaded bands of the chart, one per region: a region shared by many traces is painted once, else its grey and its text pile up. */
function nzBands(p, g, its, sr, X, H, right) {
  const by = new Map();
  for (const it of its) {
    const z = sr.some(q => q.key === it.key) && nzZone(p, it); if (!z) continue;
    const k = [Math.min(z[0], z[1]), Math.max(z[0], z[1])].join("|"), e = by.get(k);
    if (e) e.its.push(it); else by.set(k, { a: Math.min(z[0], z[1]), b: Math.max(z[0], z[1]), its: [it] });
  }
  for (const e of by.values()) {
    const xa = Math.max(X(e.a), M.l), xb = Math.min(X(e.b), right); if (!(xb > xa)) continue;
    g.fillStyle = "rgba(120,120,120,.18)"; g.fillRect(xa, M.t, xb - xa, H - M.t - M.b);
    nzPaint(g, p, e.its, xa, xb, H - M.b);
  }
}

/** The text on the shaded band (bottom, small); a warning shows as a mark so it is never colour alone. With more than one trace each has its own SD
 * (in the table), so the band names only the interval and its scope. */
function nzPaint(g, p, its, xa, xb, yb) {
  const warn = its.some(it => nzFact(p, it)?.flags.length), it = its[0], z = nzZone(p, it);
  const txt = (warn ? "⚠ " : "") + (its.length === 1 ? nzLine(p, it) : nzT("noise.pending", { a: nzFmt(Math.min(z[0], z[1])), b: nzFmt(Math.max(z[0], z[1])), scope: nzT(nzScope(it) === "trace" ? "noise.scope.trace" : "noise.scope.file") }));
  g.save(); g.font = "11px system-ui"; g.fillStyle = ecss("--ink"); g.textBaseline = "bottom";
  g.beginPath(); g.rect(xa, yb - 16, Math.max(0, xb - xa), 16); g.clip(); g.fillText(txt, xa + 3, yb - 3); g.restore();
}

/** A pick: the region belongs to this record only. */
function nzPick(p, it, z) {
  it.nz = { z, scope: "file" }; nzDrop(p, it.id);
  nearMsg(nzLine(p, it));
}

/** «Every file of this trace»: the legacy trace scope (p.noise[ion]), the records of the trace follow it. */
function nzToTrace(p, it) {
  const z = nzZone(p, it); if (!z) return;
  pushIh(p, intSnap(p));
  p.noise = { ...(p.noise || {}), [it.ion]: z };
  p.ints.forEach(i => { if (i.ion === it.ion) delete i.nz; });
  draw(p); uiSave(); window.MANINT?.sync();
}

window.NOISEINFO = { line: nzLine, bands: nzBands, pick: nzPick, toTrace: nzToTrace, zoneOf: nzZone, fact: nzFact, setFact: nzSet, keepFacts: nzKeep, dropFact: nzDrop, facts: { delete: () => false } };   // `facts.delete(id)` is what eventi.js calls on a pick: a fact of an old region is ignored by region (nzFact), so nothing to drop there

// the entry of the context menu of a chromatogram: shown on a window that has a region of its own
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.noise", group: "tools", order: 2, views: ["chrom", "xic", "mrm"],
  rows: (c) => { const at = c.p.ints ? c.p.ints.filter(i => c.x >= Math.min(i.a, i.b) && c.x <= Math.max(i.a, i.b)) : [], sel = at.find(i => i.id === c.p.isel), it = sel ? (sel.nz ? sel : null) : at.find(i => i.nz);   // the selected window under the cursor decides (no entry when it has no region of its own); with none selected there, the first with a region
    return it && it.nz ? [{ name: nzT("int.menu.noiseTrace"), icon: null, run: () => nzToTrace(c.p, it) }] : []; } });
