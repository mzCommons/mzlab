// @ts-check
// @ts-strict
// Chromatogram cascade of the RT x m/z map: a modal over the page that draws `api/mapcascade` (Rust: the top N m/z columns of the region, background
// taken away, each a trace over RT) as stacked lines, lowest m/z at the bottom, the m/z and the height written beside each line. Opened by the
// «Cascade» button of the 2D map panel with its file and region; the panel stays as it is. Only measures are shown, no labels or candidates.
/** @param {string} k @param {Record<string, any>} [o] */
const T = (k, o) => I18N.t(k, o);
const CSS = `dialog.casc{width:min(1100px,96vw);height:min(760px,92vh);padding:10px;border:1px solid var(--line);border-radius:8px;background:var(--bg);color:var(--ink);overflow:hidden;max-width:none;max-height:none;margin:auto;display:none;flex-direction:column;gap:8px}
dialog.casc[open]{display:flex}dialog.casc::backdrop{background:rgba(0,0,0,.45)}.casc-bar{display:flex;gap:10px;align-items:center;flex-wrap:wrap}.casc-bar b{margin-right:auto}
.casc-cv{flex:1;min-height:0;width:100%;display:block}.casc-msg{min-height:1.2em}`;
const b64f = (/** @type {string} */ s) => { const bin = atob(s), u = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i); return new Float32Array(u.buffer); };

/** Decimals of the RT ticks `step` min apart: a narrow window never repeats a number (as `rt_decimals` of the SVG). @param {number} step */
const rtDecimals = step => step >= 0.5 ? 1 : step >= 0.05 ? 2 : step >= 0.005 ? 3 : 4;
/** Colours of the saved image, those of the SVG: the page theme never reaches a file. */
const PAPER = { bg: "#fff", ink: "#222", line: "#888", acc: "#1f6fb2" };

/** The ridgeline of the answer `j` of `api/mapcascade` on a canvas of css size w x h: one baseline per channel, all on one height scale.
 * @param {HTMLCanvasElement} cv @param {Record<string, any>} j @param {number} w @param {number} h @param {{bg: string, ink: string, line: string, acc: string}} [paper] fixed colours, for a file */
export function paint(cv, j, w, h, paper) {
  const d = window.devicePixelRatio || 1; cv.width = Math.round(w * d); cv.height = Math.round(h * d);
  const g = /** @type {CanvasRenderingContext2D} */ (cv.getContext("2d")); g.setTransform(d, 0, 0, d, 0, 0);
  const css = getComputedStyle(cv), ink = paper?.ink || css.color, line = paper?.line || css.getPropertyValue("--line") || ink, acc = paper?.acc || css.getPropertyValue("--accent") || ink;
  g.clearRect(0, 0, w, h); if (paper) { g.fillStyle = paper.bg; g.fillRect(0, 0, w, h); } g.font = "12px sans-serif"; g.textBaseline = "middle";
  /** @type {{mz: number, height: number, tr: Float32Array}[]} */
  const ch = j.channels.map((/** @type {Record<string, any>} */ c) => ({ mz: c.mz, height: c.height, tr: b64f(c.data) }));
  const L = 78, R = 78, top = 10, bot = 44, n = ch.length; if (!n) return;
  const step = (h - top - bot) / (n + 0.6), amp = step * 1.6, top1 = Math.max(...ch.map(c => c.height)) || 1, dec = j.hr ? 4 : 1;
  // Keep the grid centres and real zeros, skipping only rows with no scan at this level.
  const sampled = j.sampled ? atob(j.sampled) : null;
  const x = (/** @type {number} */ i) => L + (w - L - R) * (i + 0.5) / j.nrt;
  g.strokeStyle = line; g.beginPath(); g.moveTo(L, h - bot); g.lineTo(w - R, h - bot); g.stroke();
  g.fillStyle = ink; g.textAlign = "center";
  const rt0 = j.rt0, rt1 = j.rt1, nt = 6, places = rtDecimals((rt1 - rt0) / nt);
  for (let t = 0; t <= nt; t++) { const rt = rt0 + (rt1 - rt0) * t / nt; g.fillText(rt.toFixed(places), L + (w - L - R) * t / nt, h - bot + 12); }
  g.fillText(T("casc.rt"), L + (w - L - R) / 2, h - 10);
  ch.forEach((c, k) => {
    const base = h - bot - k * step;
    g.strokeStyle = acc; g.lineWidth = 1.2; g.beginPath();
    let count = 0, px = 0, py = 0;
    c.tr.forEach((v, i) => {
      if (sampled && !sampled.charCodeAt(i)) return;
      px = x(i); py = base - v / top1 * amp;
      if (count++) g.lineTo(px, py); else g.moveTo(px, py);
    });
    if (count === 1) { g.arc(px, py, 1.5, 0, 2 * Math.PI); g.fillStyle = acc; g.fill(); }
    else g.stroke();
    g.strokeStyle = line; g.lineWidth = 0.5; g.beginPath(); g.moveTo(L, base); g.lineTo(w - R, base); g.stroke();
    g.fillStyle = ink; g.textAlign = "right"; g.fillText(c.mz.toFixed(dec), L - 6, base - 6);
    g.textAlign = "left"; g.fillText(c.height.toExponential(2), w - R + 6, base - 6);
  });
}

/** Opens the cascade of the file and region of the map panel `p`. @param {Record<string, any>} p @param {HTMLElement} opener */
export function open(p, opener) {
  const a = p._a; if (!a || !a.f || a.pda || a.ref) return;
  if (!document.getElementById("casc-css")) { const s = document.createElement("style"); s.id = "casc-css"; s.textContent = CSS; document.head.appendChild(s); }
  const f = a.f, lv = f.lv || 1, hr = !!(window.HR && HR.isHr(f, lv)), st = { n: 15, bg: true };
  const dlg = document.createElement("dialog"); dlg.className = "casc"; dlg.setAttribute("aria-label", T("casc.title"));
  dlg.innerHTML = h`<div class="casc-bar"><b>${T("casc.title")}</b><label>${T("casc.n")} <input data-c="n" class="mzf" type="number" min="1" max="100" value="${st.n}" aria-label="${T("casc.n")}"></label>` +
    h`<label><input type="checkbox" data-c="bg"${raw(st.bg ? " checked" : "")}> ${T("casc.bg")}</label><button data-c="png">${T("casc.png")}</button><button data-c="svg">${T("casc.svg")}</button><button data-c="close">${T("m3d.close")} (Esc)</button></div>` +
    h`<div class="casc-msg muted" role="status"></div><canvas class="casc-cv" aria-label="${T("casc.canvas")}"></canvas>`;
  document.body.appendChild(dlg);
  const Q = (/** @type {string} */ k) => /** @type {any} */ (dlg.querySelector(`[data-c="${k}"]`)), cv = /** @type {HTMLCanvasElement} */ (dlg.querySelector(".casc-cv")), msg = /** @type {HTMLElement} */ (dlg.querySelector(".casc-msg"));
  /** @type {Record<string, any> | null} */ let last = null; let gen = 0;
  const redraw = () => { if (last) paint(cv, last, cv.clientWidth, cv.clientHeight); };
  function exportsEnabled(/** @type {boolean} */ on) {
    Q("png").disabled = !on; Q("svg").disabled = !on || !last || !last.channels.length;
    const table = dlg.querySelector("button.tdbtn");
    if (table instanceof HTMLButtonElement) table.disabled = !on;
  }
  async function load() {
    last = null; exportsEnabled(false); cv.getContext("2d")?.clearRect(0, 0, cv.width, cv.height);
    const my = ++gen; msg.textContent = T("m3d.loading");
    const q = `api/mapcascade?k=${f.k}&level=${lv}&rt0=${a.x0}&rt1=${a.x1}&mz0=${a.y0}&mz1=${a.y1}&nrt=600&sampled=1&nmz=${hr ? 1024 : Math.max(2, Math.ceil(a.y1 - a.y0))}&mzscale=${hr ? "log" : "lin"}&n=${st.n}&bg=${st.bg ? 1 : 0}`;
    try { const j = await J(q); if (my !== gen) return; last = j; msg.textContent = j.channels.length ? T("casc.found", { n: j.channels.length }) : T("casc.none"); redraw(); exportsEnabled(true); }
    catch (e_) { const e = /** @type {Lanciato} */ (e_); if (my === gen) msg.textContent = e && e.message ? e.message : T("m3d.err.load"); }
  }
  Q("n").addEventListener("change", () => { const v = Math.round(+Q("n").value); st.n = Math.min(100, Math.max(1, v || 15)); Q("n").value = st.n; load(); });
  Q("bg").addEventListener("change", () => { st.bg = Q("bg").checked; load(); });
  Q("close").addEventListener("click", () => dlg.close());
  Q("png").addEventListener("click", () => { const out = document.createElement("canvas"); if (last) paint(out, last, cv.clientWidth, cv.clientHeight, PAPER); out.toBlob(b => { if (b) saveBlob(b, `${f.label}_cascade.png`); }, "image/png"); });
  // the figure as SVG text: Rust draws it from the answer on screen (lazy module `cascadefig`, `api/cascade_figure`), the same bytes as the app and `trace cascade --figure`
  Q("svg").addEventListener("click", async () => {
    const data = last;
    if (!data) return;
    try {
      const r = await fetch("api/cascade_figure", { method: "POST", body: JSON.stringify(data) });
      if (r.status !== 200) throw new Error();
      const text = await r.text();
      const root = new DOMParser().parseFromString(text, "image/svg+xml").documentElement;
      if (root.localName !== "svg" || root.namespaceURI !== "http://www.w3.org/2000/svg" || root.querySelector("parsererror")) throw new Error();
      saveBlob(new Blob([text], { type: "image/svg+xml" }), `${f.label}_cascade.svg`);
      if (last === data) msg.textContent = T("casc.found", { n: data.channels.length });
    } catch (_) { if (last === data) msg.textContent = T("draw.fukui.notSaved"); }
  });
  // the same numbers as a table («Dati», tdati.js): m/z, RT of the apex, height
  if (window.TDATI) TDATI.addButton(cv, () => last && { title: T("casc.canvas"), head: ["m/z", T("tdati.col.rt"), T("tdati.col.int")], rows: last.channels.map((/** @type {Record<string, number>} */ c) => [TDATI.num(c.mz, hr ? 4 : 1), TDATI.num(c.rt_apex, 3), TDATI.num(c.height, 1)]), note: T("casc.found", { n: last.channels.length }) });
  const stopRo = FRAME.ro(cv, redraw);
  dlg.addEventListener("close", () => { stopRo(); dlg.remove(); if (opener && opener.isConnected) opener.focus(); });
  window.__casc = { paint, get last() { return last; } };
  dlg.showModal(); load();
}
