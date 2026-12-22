// @ts-strict
// @ts-check
// The strip above a saved or copied panel image: the caption, then what the panel says in HTML (colour key, colour scale of a map).
// Loaded with the first image. The pixels of the plot are never touched: a long text wraps and the image grows in height.

/** @typedef {{ color?: string, dash?: number[], w?: number, bar?: string[], text?: string }} Bit a swatch, a colour bar or a text */
/** @typedef {{ bits: Bit[], width: number }} Item a swatch and its words are never separated */
const PAD = 14, CAP = 17, KEY = 16, GAP = 14, SWATCH = 18, BAR = 90, MAX = 120;
const FONT = { cap: "12px system-ui", key: "11px system-ui" };

/** Breaks at spaces, and inside a file name that is wider than the image. @param {CanvasRenderingContext2D} g @param {string} text @param {number} width */
export function wrap(g, text, width) {
  const out = [];
  let line = "";
  const wide = (/** @type {string} */ s) => g.measureText(s).width > width;
  for (const word of text.match(/\s+|\S+/g) || []) {
    if (line && wide(line + word)) { out.push(line); line = ""; }
    if (!line && !word.trim()) continue;
    for (const c of word) { if (line && wide(line + c)) { out.push(line); line = ""; } line += c; }
  }
  return line.trim() ? [...out, line] : out;
}

const ROW = 34;          // a stacked row writes its own name, cut after these characters (grafici.js)
/** Every trace that shares its axes with another one, or whose name is cut on its row. @param {Pannello} p @returns {Bit[][]} */
function traces(p) {
  const a = p._a || {};
  /** @type {Bit[][]} */ let out = [];
  if (a.uvd) out = a.uvd.ser.map((/** @type {Bag} */ s) => [{ color: E.files[s.k]?.color || ecss("--muted") }, { text: s.label }]);
  else if (p.type === "spec") out = (a.data || []).map((/** @type {Bag} */ x, /** @type {number} */ i) => [{ color: a.figureColors?.[i] || x.f.color }, { text: x.f.label + (x.multi ? ` · ${I18N.t("dda.kid.prec", { prec: x.prec })}` : "") }]);
  else if (a.sr && !(a.stk && a.sr.every((/** @type {Bag} */ s) => s.grp == null && s.name.length <= ROW))) {
    const one = oneFile();
    out = a.sr.map((/** @type {Bag} */ s) => [{ color: s.color, dash: s.dash, w: s.w }, { text: one && hovName(s, a.sr.length) || s.name }]);
  }
  out = [...new Map(out.map(b => [JSON.stringify(b), b])).values()];
  if (out.length > MAX) out = [...out.slice(0, MAX), [{ text: I18N.t("figure.key.more", { n: out.length - MAX }) }]];
  return out.length > 1 ? out : [];
}

/** The scale of a map, read from its legend: the image says what the panel says. @param {Pannello} p @returns {Bit[][]} */
function mapScale(p) {
  /** @type {Bit[]} */ const bits = [];
  for (const el of p.leg.querySelectorAll("i.sq,.cbar,.dl,.sm")) {
    const css = /** @type {HTMLElement} */ (el).style.background;
    if (el.classList.contains("cbar")) bits.push({ bar: css.match(/rgba?\([^)]*\)|#[0-9a-f]{3,8}/gi) || [] });
    else if (el.matches("i.sq")) bits.push({ color: css });
    else if (el.textContent?.trim()) bits.push({ text: el.textContent.trim().replace(/\s+/g, " ") });
  }
  return bits.length ? [bits] : [];
}

/** @param {CanvasRenderingContext2D} g @param {Bit} b @param {number} x @param {number} y middle of the row @returns {number} width */
function bit(g, b, x, y) {
  if (b.text != null) { g.fillStyle = "#222"; g.fillText(b.text, x, y); return g.measureText(b.text).width; }
  if (b.bar) {
    const fill = g.createLinearGradient(x, 0, x + BAR, 0);
    b.bar.forEach((c, i, all) => fill.addColorStop(all.length > 1 ? i / (all.length - 1) : 0, c));
    g.fillStyle = fill; g.fillRect(x, y - 5, BAR, 10); g.strokeStyle = "#999"; g.lineWidth = 0.5; g.strokeRect(x, y - 5, BAR, 10);
    return BAR;
  }
  g.strokeStyle = b.color || "#222"; g.lineWidth = b.w == null ? 8 : 2 * b.w; g.setLineDash(b.dash || []);
  g.beginPath(); g.moveTo(x, y); g.lineTo(x + (b.w == null ? 10 : SWATCH), y); g.stroke(); g.setLineDash([]);
  return b.w == null ? 10 : SWATCH;
}

/** The strip of panel `p` for an image `width` CSS pixels wide. @param {Pannello} p @param {number} width */
export function strip(p, width) {
  const g = document.createElement("canvas").getContext("2d");
  if (!g) throw new Error(I18N.t("panel.dl.nodata"));
  const room = Math.max(60, width - 2 * PAD);
  g.font = FONT.cap;
  const cap = wrap(g, plotCaption(p), room);
  g.font = FONT.key;
  /** @type {{ x: number, row: number, b: Bit }[]} */ const placed = [];
  let row = 0, x = 0;
  const size = (/** @type {Bit} */ b) => b.text != null ? g.measureText(b.text).width : b.bar ? BAR : b.w == null ? 10 : SWATCH;
  for (const item of p.type === "map" ? mapScale(p) : traces(p)) {
    const whole = item.reduce((t, b) => t + size(b) + 5, -5);
    if (x && x + whole > room) { row++; x = 0; }
    for (const b of item) {
      const from = x;
      for (const text of b.text == null ? [undefined] : size(b) > room - x ? wrap(g, b.text, room - x > 80 ? room - x : room) : [b.text]) {
        const part = text == null ? b : { text };
        if (x && x + size(part) > room + 0.5) { row++; x = from < room / 3 ? from : 0; if (x + size(part) > room + 0.5) x = 0; }
        placed.push({ x, row, b: part }); x += size(part) + 5;
      }
    }
    x += GAP - 5;
  }
  const top = cap.length * CAP + 10, height = top + (placed.length ? (row + 1) * KEY + 4 : 0);
  return { height, paint: (/** @type {CanvasRenderingContext2D} */ to) => {
    to.textBaseline = "middle"; to.font = FONT.cap; to.fillStyle = "#222";
    cap.forEach((s, i) => to.fillText(s, PAD, 5 + CAP * (i + 0.5)));
    to.font = FONT.key;
    for (const { x: at, row: r, b } of placed) bit(to, b, PAD + at, top + KEY * (r + 0.5));
  } };
}
