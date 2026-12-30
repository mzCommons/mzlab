// @ts-strict
// Tools under the mirror of the «Libraries» tab (LIB-MIRROR-TOOLS): loss labels on the matched peaks, the «What is it?» window for the same spectrum,
// the mirror saved as PNG or SVG with its scores written on it, and the chosen candidate copied as one tab-separated row. Imported by ident-pannello.js.
// The labels and the saved figure are drawn from the geometry LIB.mirror leaves in `cv._mg`; nothing here changes the search or the scores.
const W = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a = undefined) => W.I18N.t(k, a);
const SUB = "₀₁₂₃₄₅₆₇₈₉";
const ROW = 13;   // vertical pitch of the loss labels: an 11 px label and a hair of air
const HALO = 'stroke="#fff" stroke-width="3" paint-order="stroke" stroke-linejoin="round"';   // a white edge keeps a label readable where a bar of a neighbour crosses it
const ELEMENTS = "C:0-12,H:0-24,N:0-4,O:0-6,S:0-2";   // the same small set «What is it?» uses for a mass difference

/** The row of buttons under the mirror (empty string without a candidate): loss labels switch and enlarge (only with a precursor), PNG, SVG, copy SVG, copy row. */
export function toolsHtml(/** @type {boolean} */ lossOn, /** @type {boolean} */ prec = true) {
  const btn = (/** @type {string} */ id, /** @type {string} */ key) => `<button type="button" id="idn-${id}" title="${EH(t(`bn.idn.mx.${key}Tip`))}">${EH(t(`bn.idn.mx.${key}`))}</button>`;
  return `<div class="idn-row sm idn-mt" id="idn-mt">${prec ? `<label class="idn-sw" title="${EH(t("bn.idn.mx.lossTip"))}"><input type="checkbox" role="switch" id="idn-loss"${lossOn ? " checked" : ""}> ${EH(t("bn.idn.mx.loss"))}</label>${btn("big", "big")}` : ""}${btn("png", "png")}${btn("svg", "svg")}${btn("svgc", "svgCopy")}${btn("row", "row")}</div>`;
}

/** The matched peaks of the experimental side with their loss from the precursor; a loss under 0.5 is the precursor itself and gets no label. */
function lossesOf(/** @type {any} */ m) {
  if (!m || !(m.q.prec > 0)) return [];
  const seen = new Set(), out = [];
  for (const p of m.r.pairs || []) { const i = p[0]; if (seen.has(i)) continue; seen.add(i); const d = m.q.prec - m.q.mz[i]; if (d > 0.5) out.push({ i, loss: d }); }
  return out;
}
/** Formulas already asked of the engine, by loss in tenths of a mDa (null = the engine found none). A failed request is not kept: `FAILED` lets the next switch-on ask again. */
const FORMULAS = /** @type {Map<number, string | null>} */ (new Map());
const PENDING = /** @type {Map<number, Promise<void>>} */ (new Map());
const FAILED = /** @type {Set<number>} */ (new Set());
const keyOf = (/** @type {number} */ d) => Math.round(d * 1e4);
/** The simplest formula the engine finds for a loss within 3 mDa (high resolution only), as a string with subscripts; null when there is none; throws when the request fails. */
async function formulaOf(/** @type {number} */ loss) {
  const j = await J(`api/composition?mz=${loss - 0.000548579909}&ion=${encodeURIComponent("M+.")}&tol=3&unit=mda&max=30&elements=${encodeURIComponent(ELEMENTS)}`);
  const atoms = (/** @type {string} */ f) => [...f.matchAll(/([A-Z][a-z]?)(\d*)/g)].reduce((n, x) => n + (+x[2] || 1), 0);
  const best = j.results.map((/** @type {any} */ r) => [atoms(r.formula), r.formula]).sort((/** @type {any} */ a, /** @type {any} */ b) => a[0] - b[0])[0];
  return best ? String(best[1]).replace(/\d/g, d => SUB[+d]) : null;
}
/** One request per loss, shared by every canvas that waits for it. */
function ask(/** @type {number} */ loss) {
  const k = keyOf(loss), p = PENDING.get(k); if (p) return p;
  const q = formulaOf(loss).then(f => { FORMULAS.set(k, f); }, () => { FAILED.add(k); }).finally(() => { PENDING.delete(k); });
  PENDING.set(k, q); return q;
}
const labelOf = (/** @type {number} */ loss, /** @type {boolean} */ hr) => { const f = hr ? FORMULAS.get(keyOf(loss)) : null; return `−${loss.toFixed(hr ? 4 : 1)}${f ? " " + f : ""}`; };

/** Where the loss labels go: above the m/z of each matched peak, one row up for as long as the label would touch another label (the m/z of any peak or a loss label
 * already placed). The mirror leaves 50 px of room above the tallest peak when `loss` is set (the caption takes the first row at its left). Coordinates are those of the mirror; the SVG adds its caption offset. */
export function labelsAt(/** @type {any} */ m, /** @type {(s: string) => number} */ width = s => s.length * 6, /** @type {{ x: number, y: number, w: number }[]} */ avoid = []) {
  const dec = m.r.prec > 0 && m.q.hr ? 4 : 2, hr = !!m.q.hr;
  const boxes = /** @type {{ x: number, y: number, w: number }[]} */ ([...avoid]);
  m.q.mz.forEach((/** @type {number} */ v, /** @type {number} */ i) => { if (m.lblq.has(i)) boxes.push({ x: m.X(v), y: m.mid - m.q.it[i] * m.half - 4, w: v.toFixed(dec).length * 6.5 }); });
  // The strongest peaks place first. A label that finds no free row up to the top of the plot is left out, never drawn over another one;
  // a zoom spreads the peaks apart and brings it back.
  const placed = new Map(lossesOf(m).sort((a, b) => m.q.it[b.i] - m.q.it[a.i] || a.i - b.i).flatMap(({ i, loss }) => {
    const x = m.X(m.q.mz[i]), w = width(labelOf(loss, hr)); let y = m.mid - m.q.it[i] * m.half - 17;
    const busy = (/** @type {number} */ yy) => boxes.some(b => Math.abs(b.x - x) < (b.w + w) / 2 && Math.abs(b.y - yy) < ROW);
    while (y > 12 && busy(y)) y -= ROW;
    if (y < 12 || busy(y)) return [];
    boxes.push({ x, y, w });
    return [[i, { x, y, loss }]];
  }));
  return [...placed.keys()].sort((a, b) => a - b).map(i => /** @type {any} */ (placed.get(i)));
}

/** The box of the «Experimental» caption at baseline `y` of the figure it is drawn in, so a loss label never lands on it. */
const captionBox = (/** @type {any} */ m, /** @type {number} */ w, /** @type {number} */ y) => ({ x: m.X(m.lo) + 4 + w / 2, y, w });

/** Writes the loss on every matched peak of the mirror `cv`. In high resolution the formulas the engine finds arrive later: `again()` redraws the mirror once they are in. */
/** Forgets the formulas that could not be asked, so switching the labels on again retries them. */
export function retryFormulas() { FAILED.clear(); }

export function paintLoss(/** @type {HTMLCanvasElement} */ cv, /** @type {() => void} */ again) {
  const m = /** @type {any} */ (cv)._mg, g = cv.getContext("2d"); if (!g) return;
  g.save(); g.font = typeof fpx === "function" ? fpx(11) : "11px system-ui";
  const rows = labelsAt(m, s => g.measureText(s).width, [captionBox(m, g.measureText(t("lib.plot.exp")).width, m.mid - m.half - 20)]); if (!rows.length) { g.restore(); return; }
  const hr = !!m.q.hr; cv.dataset.loss = JSON.stringify(rows.map(r => labelOf(r.loss, hr))); g.fillStyle = getComputedStyle(cv).getPropertyValue("--ink") || "#222"; g.textAlign = "center";
  for (const r of rows) g.fillText(labelOf(r.loss, hr), r.x, r.y);
  g.restore();
  if (!hr) return;
  const todo = rows.filter(r => !FORMULAS.has(keyOf(r.loss)) && !FAILED.has(keyOf(r.loss)));
  if (todo.length) Promise.all(todo.map(r => ask(r.loss))).then(() => { if (cv.isConnected) again(); });
}

/** The precursor difference as text; one that rounds to zero has no minus sign. */
export const deltaText = (/** @type {number} */ d, /** @type {string} */ unit) => (unit === "ppm" ? d.toFixed(1).replace(/^-0\.0$/, "0.0") : ((d >= 0 ? "+" : "") + d.toFixed(4)).replace(/^-0\.0000$/, "+0.0000"));
export const caption = (/** @type {any} */ r, /** @type {any} */ m, /** @type {string} */ unit, /** @type {string} */ bare) => {
  const an = r.scope?.supported_resolution === "analog";        // a related structure, never "the compound"
  const d = r.dprec != null ? deltaText(r.dprec, unit) + " " + unit : "–";
  const prec = m.q.prec > 0 ? [t("bn.idn.mx.prec", { mz: Number(m.q.prec).toFixed(4) })] : [], ei = r.score != null ? [`${t("bn.idn.ei.score")} ${r.score.toFixed(2)}`, `${t("bn.idn.ei.rev")} ${r.rev.toFixed(2)}`] : [];
  return [
    [an ? `${t("lib.an.name")}: ${bare}` : bare, r.formula, r.type, r.lib].filter(Boolean).join(", "),
    [...prec, ...ei, `${t("lib.col.entropy")} ${r.ent.toFixed(2)}`, `${t(an ? "lib.an.mcos" : "lib.col.cosine")} ${r.cos.toFixed(2)}`, `${r.shared}/${m.q.mz.length}`, ...(ei.length ? [] : [`Δ ${d}`])].join(" · "),
  ];
};

/** The mirror as an SVG string on white, with the two caption lines on top; the colours are fixed so a figure made on a dark theme still prints. */
export function svgOf(/** @type {HTMLCanvasElement} */ cv, /** @type {string[]} */ lines, /** @type {boolean} */ withLoss) {
  const m = /** @type {any} */ (cv)._mg, w = m.W, hh = m.H, top = 12 + lines.length * 18, ml = m.X(m.lo), mr = w - m.X(m.hi), base = top + hh;
  const pairs = /** @type {number[][]} */ (m.r.pairs || []), qm = new Set(pairs.map(p => p[0])), lm = new Set(pairs.map(p => p[1])), sh = new Set(pairs.filter(p => p[2]).map(p => p[0]));
  // as on the screen (LIB.mirror): a peak with only its neutral loss in common has its own colour, and a rarer matched peak a thicker bar
  const col = (/** @type {Set<number>} */ set, /** @type {number} */ i, /** @type {boolean} */ shifted, /** @type {boolean} */ loss) => (shifted ? "#009E73" : loss ? "#D55E00" : set.has(i) ? "#0072B2" : "#8a8f98");
  const weight = W.mirrorWeight ? W.mirrorWeight(m.r) : () => 2;
  const f = (/** @type {number} */ v) => +v.toFixed(2), dec = m.r.prec > 0 && m.q.hr ? 4 : 2, out = /** @type {string[]} */ ([]);
  out.push(`<rect width="${w}" height="${base}" fill="#fff"/>`);
  // A caption or library name wider than the figure is cut with an ellipsis (about 0.6 em per character); the full text stays in a <title>.
  const fit = (/** @type {string} */ s, /** @type {number} */ size, /** @type {number} */ room) => { const n = Math.max(4, Math.floor(room / (size * 0.6))); return [...s].length > n ? { text: [...s].slice(0, n - 1).join("") + "…", full: s } : { text: s, full: "" }; };
  const label = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ size, /** @type {string} */ s, /** @type {string} */ extra = "") => { const c = fit(s, size, w - x - 14); return `<text x="${f(x)}" y="${f(y)}" font-size="${size}" ${extra} fill="#222">${c.full ? `<title>${EH(c.full)}</title>` : ""}${EH(c.text)}</text>`; };
  lines.forEach((l, i) => out.push(label(14, 18 + i * 18, i ? 12 : 14, l, `font-weight="${i ? 400 : 600}"`)));
  const bars = (/** @type {number[]} */ mz, /** @type {number[]} */ it, /** @type {Set<number>} */ set, /** @type {number} */ dir, /** @type {Set<number>} */ shifted) => mz.forEach((x, i) => {
    const px = f(m.X(x)), len = it[i] * m.half, c = col(set, i, shifted.has(i), !!(dir > 0 ? m.nlq : m.nll)?.has(i));
    out.push(`<line x1="${px}" y1="${f(top + m.mid)}" x2="${px}" y2="${f(top + m.mid - dir * len)}" stroke="${c}" stroke-width="${set.has(i) ? weight(dir, i) : 1.3}"/>`);
    if ((dir > 0 ? m.lblq : m.lbll).has(i)) out.push(`<text x="${px}" y="${f(top + m.mid - dir * len - (dir > 0 ? 4 : -13))}" font-size="11" text-anchor="middle" fill="${c}" ${HALO}>${x.toFixed(dec)}</text>`);
  });
  const lsh = new Set(pairs.filter(p => p[2]).map(p => p[1]));
  bars(m.q.mz, m.q.it, qm, 1, sh); bars(m.r.mz, m.r.it, lm, -1, lsh);
  out.push(`<line x1="${f(ml)}" y1="${f(top + m.mid)}" x2="${f(w - mr)}" y2="${f(top + m.mid)}" stroke="#bbb"/>`);
  if (withLoss) for (const r of labelsAt(m, undefined, [captionBox(m, t("lib.plot.exp").length * 6.6, m.mid - m.half - 20)])) out.push(`<text x="${f(r.x)}" y="${f(top + r.y)}" font-size="11" text-anchor="middle" fill="#222" ${HALO}>${EH(labelOf(r.loss, !!m.q.hr))}</text>`);
  const ax = top + hh - 28, step = [1, 2, 5, 10, 20, 25, 50, 100, 200].find(v => (m.hi - m.lo) / v <= 9) || 500;
  out.push(`<line x1="${f(ml)}" y1="${f(ax)}" x2="${f(w - mr)}" y2="${f(ax)}" stroke="#777"/>`);
  for (let v = Math.ceil(m.lo / step) * step; v <= m.hi; v += step) out.push(`<line x1="${f(m.X(v))}" y1="${f(ax)}" x2="${f(m.X(v))}" y2="${f(ax + 4)}" stroke="#777"/><text x="${f(m.X(v))}" y="${f(ax + 16)}" font-size="11" text-anchor="middle" fill="#555">${v}</text>`);
  out.push(`<text x="${f(ml + 4)}" y="${f(top + m.mid - m.half - 20)}" font-size="12" fill="#222">${EH(t("lib.plot.exp"))}</text>${label(ml + 4, top + m.mid + m.half + 27, 12, m.r.name || t("lib.plot.lib"))}`);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${base}" viewBox="0 0 ${w} ${base}" font-family="system-ui, sans-serif" role="img" aria-label="${EH(lines[0] || "")}">${out.join("")}</svg>`;
}

const slug = (/** @type {string} */ s) => String(s || "").normalize("NFKD").replace(/[^A-Za-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "x";
/** Copies the SVG of the mirror as text (what vector editors take on paste); the toast says when the clipboard is not there. */
async function copySvg(/** @type {HTMLCanvasElement} */ cv, /** @type {any} */ r, /** @type {string} */ unit, /** @type {string} */ bare, /** @type {boolean} */ withLoss) {
  const m = /** @type {any} */ (cv)._mg; if (!m) return;
  try { await W.clipboardCopy({ "text/plain": svgOf(cv, caption(r, m, unit, bare), withLoss) }); W.toast?.(t("bn.idn.mx.svgCopied")); } catch (_) { W.toast?.(t("bn.idn.mx.noCopy")); }
}
/** Saves the mirror of the chosen candidate as `png` or `svg`. */
async function saveFigure(/** @type {HTMLCanvasElement} */ cv, /** @type {"png" | "svg"} */ kind, /** @type {any} */ r, /** @type {string} */ unit, /** @type {string} */ bare, /** @type {boolean} */ withLoss) {
  const m = /** @type {any} */ (cv)._mg; if (!m) return;
  const svg = svgOf(cv, caption(r, m, unit, bare), withLoss), name = `mirror-${slug(bare)}-${slug(r.lib)}.${kind}`;
  if (kind === "svg") { W.saveBlob(new Blob([svg], { type: "image/svg+xml" }), name); return; }
  const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    const img = new Image(); img.src = url; await img.decode();
    const c = document.createElement("canvas"), k = 2; c.width = m.W * k; c.height = img.naturalHeight * k;
    const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); g.fillStyle = "#fff"; g.fillRect(0, 0, c.width, c.height); g.drawImage(img, 0, 0, c.width, c.height);
    const blob = await new Promise(res => c.toBlob(res, "image/png")); if (blob) W.saveBlob(blob, name);
  } finally { URL.revokeObjectURL(url); }
}

/** The chosen candidate as a header line and one row, tab separated (the shape every table of the program copies). Shared and searched peaks are two numbers: a spreadsheet reads «4/5» as a date. */
function rowOf(/** @type {any} */ r, /** @type {number} */ nq, /** @type {string} */ unit, /** @type {string} */ bare) {
  const an = r.scope?.supported_resolution === "analog";
  const head = [t(an ? "lib.an.name" : "lib.col.name"), t("bn.idn.mx.formula"), t("lib.col.adduct"), t("lib.col.library"), t("lib.col.instrument"), "CE", t("lib.col.entropy"), t(an ? "lib.an.mcos" : "lib.col.cosine"), t("lib.col.shared"), t("bn.idn.mx.queryPeaks"), `${t("lib.col.dprec")} (${unit})`, t("bn.idn.mx.libPrec"), "InChIKey", t("lib.col.supports"), t("lib.col.stereo"), ...(r.score != null ? [t("bn.idn.ei.score"), t("bn.idn.ei.rev")] : [])];
  const row = [bare, r.formula, r.type, r.lib, r.inst, r.ce, r.ent != null ? +r.ent.toFixed(3) : "", r.cos != null ? +r.cos.toFixed(3) : "", r.shared, nq, r.dprec != null ? +r.dprec.toFixed(unit === "ppm" ? 2 : 4) : "", r.prec ? +Number(r.prec).toFixed(4) : "", r.ik, r.scope?.supported_resolution ?? "", r.scope?.stereochemistry ?? "", ...(r.score != null ? [+r.score.toFixed(3), +r.rev.toFixed(3)] : [])];
  return `${head.join("\t")}\n${row.map(v => String(v ?? "").replace(/[\t\r\n]+/g, " ")).join("\t")}`;
}

/** Wires the buttons of `toolsHtml` inside `b`. `get()` gives the chosen candidate and the unit; `redraw` repaints the mirror; `enlarge` opens the «What is it?» window. */
export function wireTools(/** @type {HTMLElement} */ b, /** @type {{ lossOn: () => boolean, setLoss: (on: boolean) => void, pick: () => { r: any, unit: string, nq: number, bare: string } | null, redraw: () => void, enlarge: () => void, sp: any }} */ o) {
  const q = (/** @type {string} */ s) => /** @type {HTMLElement | null} */ (b.querySelector(s)), cv = () => /** @type {HTMLCanvasElement | null} */ (b.querySelector("#idn-mir"));
  const sw = /** @type {HTMLInputElement | null} */ (q("#idn-loss")); if (sw) sw.onchange = () => { if (sw.checked) retryFormulas(); o.setLoss(sw.checked); o.redraw(); };
  const big = q("#idn-big"); if (big) big.onclick = () => o.enlarge();
  for (const kind of /** @type {const} */ (["png", "svg"])) { const el = q(`#idn-${kind}`); if (el) el.onclick = () => { const c = cv(), p = o.pick(); if (c && p) saveFigure(c, kind, p.r, p.unit, p.bare, o.lossOn()); }; }
  const sc = q("#idn-svgc"); if (sc) sc.onclick = () => { const c = cv(), p = o.pick(); if (c && p) copySvg(c, p.r, p.unit, p.bare, o.lossOn()); };
  const row = q("#idn-row"); if (row) row.onclick = async () => {
    const p = o.pick(); if (!p) return; const txt = rowOf(p.r, p.nq, p.unit, p.bare);
    // the provenance line is added by the engine; the shared formatter gives the bare row back when it cannot, and the toast says which one was copied
    const tsv = typeof PROV !== "undefined" ? PROV.tsv(txt, { p: o.sp, table: "library-mirror" }) : Promise.resolve(txt);
    try { await W.clipboardCopy({ "text/plain": tsv }); W.toast?.(t(/^# mzLab /.test(await tsv) ? "bn.idn.mx.copied" : "bn.idn.mx.copiedBare")); } catch (_) { W.toast?.(t("bn.idn.mx.noCopy")); }
  };
}
