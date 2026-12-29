// Capture a single absolute-intensity MS1 spectrum or TIC/BPC for vector export.
// Add the numeric frame and requested captions separately from the trace.
// Externally tagged variants follow mzlab-core/src/figure_scene.rs.
const MAX_PRIMITIVES = 4096;
function rgb(/** @type {string} */ hex) {
  if (typeof hex !== "string" || !/^#[0-9a-f]{6}$/i.test(hex)) return null;
  return Object.freeze([1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)));
}

/** Capture one completed, unmodified MS1 stick plot or decline the whole layer.
 * No legend HTML, tooltip text, filenames or references to live arrays escape.
 * @param {Bag} p
 */
export function captureCentroidLayer(p) {
  const a = p?._a, cv = p?.cv, selection = a?.figureSelection;
  if (p?.type !== "spec" || p.level !== 1 || p.uv || p.iso || p.dots || p.sty || p.meas || p.rul ||
      p.amp?.length || p.fm?.length || p.anns?.length || p.noCont || p.zoomY || p._exp ||
      p._spectrumList?.mode === "list" || !cv?.isConnected || !selection ||
      a.figureToken == null || a.figureToken !== p._tok ||
      Object.keys(selection).some(k => selection[k] !== p[k])) return null;
  if (a.data?.length !== 1 || a.hrp || a.flags?.length || a.cmarks?.length ||
      !Array.isArray(a.lbls) || a.lbls.length >= MAX_PRIMITIVES ||
      !Number.isInteger(a.dec) || a.dec < 0 || a.dec > 12 ||
      !Number.isFinite(a.x0) || !Number.isFinite(a.x1) || a.x0 >= a.x1 ||
      !Number.isFinite(a.ymax) || a.ymax <= 0 || a.ymin !== 0 ||
      typeof a.X !== "function" || typeof a.Y !== "function") return null;
  const range = p.zoom ?? a.full;
  if (range?.[0] !== a.x0 || range[1] !== a.x1 || p._win || p.dda != null || p.duo != null) return null;
  const trace = a.data[0], d = trace?.d;
  if (!d || trace.prec != null || trace.multi || trace.tall || d.diff || d.pmz || d.y0 ||
      !Number.isInteger(d.mz?.length) || d.mz.length > 250000 || d.mz.length !== d.y?.length) return null;
  const {width, height} = cv;
  if (!Number.isInteger(width) || !Number.isInteger(height) || !(width > 0 && width <= 16384 && height > 0 && height <= 16384 &&
        width * height <= 16777216 && a.W === cv.clientWidth && a.H === cv.clientHeight)) return null;
  const t = cv.getContext("2d")?.getTransform();
  if (!t || t.a !== t.d || t.b || t.c || t.e || t.f ||
      Math.round(t.a * a.W) !== width || Math.round(t.a * a.H) !== height) return null;
  const paint = a.figurePaint;
  // A different panel may have run setup() since this frame was painted.
  if (!paint || paint.l !== M.l || paint.r !== M.r || paint.t !== M.t || paint.b !== M.b) return null;
  const scale = t.a, stroke = 1.4 * scale, base = scale * a.Y(0);
  const color = rgb(a.figureColors?.[0]), ink = rgb(paint.ink);
  if (!color || !ink || !(stroke >= 0.001 && stroke <= 256 && base > 0 && base <= height)) return null;

  // Each stick costs two points. Even 4096 sticks stay under the 250000-point
  // limit. Each approved label is at most 22 ASCII bytes, well under both text caps.
  const primitives = [], masses = new Set();
  for (let j = 0; j < d.mz.length; j++) {
    const m = d.mz[j], intensity = d.y[j];
    if (!Number.isFinite(m) || !Number.isFinite(intensity) || m < 0 || m >= 1e9 || intensity < 0) return null;
    if (m < a.x0 || m > a.x1 || intensity === 0) continue;
    if (intensity > a.ymax || primitives.length + a.lbls.length >= MAX_PRIMITIVES) return null;
    const x = scale * a.X(m), y = scale * a.Y(intensity);
    if (!(x >= 0 && x <= width && y >= 0 && y <= base)) return null;
    const points = Object.freeze([Object.freeze([x, base]), Object.freeze([x, y])]);
    primitives.push(Object.freeze({Polyline:Object.freeze({points, width:stroke, color})}));
    masses.add(m);
  }
  if (!primitives.length) return null;
  for (const b of a.lbls) {
    // picchi.js pads each horizontal hit box by 3 CSS px and places the
    // alphabetic baseline 3 px above its bottom. Only measured m/z is approved.
    if (!b || b.ann || b.nb || b.fl != null || b.text != null || !masses.has(b.m)) return null;
    const x = (b.x + 3) * scale, y = (b.y + b.h - 3) * scale, size = paint.size * scale;
    // spettro.js centres the text on its peak, but keeps it inside the plot at the edges.
    const half = (b.w - 6) / 2, at = Math.max(M.l + half + 2, Math.min(a.W - M.r - half - 2, a.X(b.m)));
    if (!(size >= 1 && size <= 1024 && x >= 0 && y >= size && y <= height && b.w > 6 &&
          x + (b.w - 6) * scale <= width && Math.abs(b.x + b.w / 2 - at) < 0.001)) return null;
    const label = {at:Object.freeze([x, y]), text:b.m.toFixed(a.dec), size, color:ink};
    primitives.push(Object.freeze({Label:Object.freeze(label)}));
  }
  return Object.freeze({width, height, background:null, primitives:Object.freeze(primitives)});
}

// Use the actual decimated vertices retained by drawLines, never raw scans.
// The canvas clips the trace just inside the y axis. Clip the same monotone
// polyline at the two x boundaries, including the interpolated crossing points.
/** @param {Bag} p */
function chromLayer(p) {
  const a = p._a, {cv} = p, {W, H, figurePaint: paint, chromLines: lines} = a;
  if (p.type !== "chrom" || !a.chromFigure?.() || !lines?.length || a.tri?.length || !paint ||
      paint.l !== M.l || paint.r !== M.r || paint.t !== M.t || paint.b !== M.b ||
      W !== cv.clientWidth || H !== cv.clientHeight || !cv.isConnected) return null;
  const range = p.zoom ?? a.full, {width, height} = cv, t = cv.getContext("2d")?.getTransform();
  if (!t || t.a !== t.d || t.b || t.c || t.e || t.f || t.a <= 0 ||
      Math.round(t.a * W) !== width || Math.round(t.a * H) !== height ||
      width > 16384 || range[0] !== a.x0 || range[1] !== a.x1) return null;
  const s = t.a, ink = rgb(paint.ink), left = M.l + 1.5, right = W - M.r;
  if (!ink || left >= right) return null;
  /** @type {Bag[]} */
  const primitives = [];
  // One polyline per trace in draw order. Every trace must pass the same checks as the single one.
  for (const line of lines) {
    const color = rgb(line.color), v = line.v, points = [];
    if (!color || !(line.width*s >= 0.001 && line.width*s <= 128) ||
        v.length < 4 || v.length > 131072 || v.length % 2) return null;
    for (let i = 0; i < v.length; i += 2) {
      const x = v[i], y = v[i+1], prev = v[i-2];
      if (!Number.isFinite(x) || !(y >= M.t && y <= H - M.b) || (i && x < prev)) return null;
      if (i && prev < left && x > left) points.push([left*s, (v[i-1] + (y-v[i-1])*(left-prev)/(x-prev))*s]);
      if (x >= left && x <= right) points.push([x*s, y*s]);
      if (i && prev < right && x > right) points.push([right*s, (v[i-1] + (y-v[i-1])*(right-prev)/(x-prev))*s]);
    }
    if (points.length < 2) return null;
    primitives.push({Polyline:{points, width:line.width*s, color}});
  }
  // Stacked rows: a thin baseline per row and its number in the colour of the trace. The names stay out.
  if (a.stk) {
    const rows = a.chromRows, line = rgb(a.rowLine);
    if (!Array.isArray(rows) || rows.length !== lines.length || !line) return null;
    const colors = rows.map(row => rgb(row.color));
    if (colors.some(c => !c) || rows.some(row => !(row.y >= M.t && row.y <= H - M.b))) return null;
    // baselines go first so the traces are drawn over them
    primitives.unshift(...rows.map(row => ({Polyline:{points:[[M.l*s, row.y*s], [right*s, row.y*s]], width:s, color:line}})));
    rows.forEach((row, i) => primitives.push({Label:{at:[(M.l+4)*s, (row.y-4)*s], text:"#" + (i + 1), size:paint.size*s, color:colors[i]}}));
  }
  for (const l of a.lbls || []) {
    // Only the numeric RT at the baseline painted by etichette-picchi.js.
    if (!l.etpk || !Number.isFinite(l.rt) || l.text !== l.rt.toFixed(2) ||
        !(l.x >= 0 && l.x+l.w <= W && l.y >= 0 && l.y+l.h <= H)) return null;
    primitives.push({Label:{at:[(l.x+3)*s, (l.y+l.h-4)*s], text:l.text, size:paint.size*s, color:ink}});
  }
  return {width, height, primitives};
}

// Replay only the shared numeric frame on a detached context. The captured
// y ticks and live renderer supply exactly the same numbers and collision rules.
// The Rust scene has horizontal labels, so move the y title above the plot.
/** @param {Bag} p */
export function captureSpectrum(p) { return capturePlot(p, false); }
/** @param {Bag} p */
export function captureChromatogram(p) { return capturePlot(p, true); }
/** @param {Bag} p @param {boolean} chrom */
function capturePlot(p, chrom) {
  try {
    const layer = chrom ? chromLayer(p) : captureCentroidLayer(p);
    if (!layer) return null;
    const a = p._a, { W, H, x0, x1, yticks, figurePaint } = a;
    const s = p.cv.getContext("2d").getTransform().a, z = fz();
    const g = document.createElement("canvas").getContext("2d");
    if (!g || !Array.isArray(yticks) || (!yticks.length && !(chrom && a.stk)) || yticks.length > 1024 ||
        !(z > 0 && Math.abs(figurePaint.size - 12*z) <= 0.051) ||
        x1 - x0 < 1e-6 || x0 < -10 || x1 > 1e9) return null;
    g.fillStyle = ecss("--ink");
    if (g.fillStyle !== figurePaint.ink) return null;
    const ink = rgb(figurePaint.ink), extra = Math.ceil(figurePaint.size * s * 2);
    const height = layer.height + extra;
    if (!ink || height > 16384 || layer.width * height > 16777216) return null;
    /** @type {Bag[]} */ const primitives = [];
    /** @type {number[][]} */ let points = [];
    g.beginPath = () => { points = []; };
    g.moveTo = g.lineTo = (x, y) => { points.push([x*s, y*s]); };
    g.stroke = () => { primitives.push({Polyline: { points, width:g.lineWidth*s, color:rgb(String(g.strokeStyle)) }}); };
    g.fillText = (text, x, y) => {
      const w = g.measureText(text).width;
      const anchor = g.textAlign === "center" ? "middle" : g.textAlign === "right" || g.textAlign === "end" ? "end" : "start";
      const left = x - (anchor === "middle" ? w/2 : anchor === "end" ? w : 0);
      if (left < 0 || left + w > W || y < 0 || y > H) throw new RangeError();
      primitives.push({Label:{at:[x*s, y*s], anchor, text:String(text), size:parseFloat(g.font)*s, color:rgb(String(g.fillStyle))}});
    };
    const n = Math.max(chrom ? 8 : 10, Math.round((W - M.l - M.r) / ((chrom ? 75 : 48)*z)));
    const ticks = nice(x0, x1, n).map((/** @type {number} */ x) => [a.X(x), x]);
    const label = tickFmt(yticks);
    frame(g, W, H, ticks, yticks.map((/** @type {number} */ y) => [a.Y(y), label(y)]));
    g.fillStyle = figurePaint.ink; g.textAlign = "center";
    g.fillText(chrom ? I18N.t("axis.rt") : "m/z", (M.l + W - M.r) / 2, H - 6*z);
    if (primitives.length + layer.primitives.length + 1 > MAX_PRIMITIVES ||
        primitives.some(item => !(item.Label || item.Polyline).color)) return null;
    const title = {at:[M.l*s, extra*0.7], text:chrom && typeof a.yTitle === "string" ? a.yTitle : I18N.t("axis.intensity"), size:figurePaint.size*s, color:ink};
    if (title.at[0] + g.measureText(title.text).width*s > layer.width) return null;
    // The frame ends just before the horizontal title. Peak labels follow all traces and stacked row numbers.
    const axesEnd = primitives.length - 1, peakCount = a.lbls?.length || 0;
    return { width:layer.width, height, extra, title, axesEnd, peakCount, primitives:[...primitives, ...layer.primitives] };
  } catch { return null; } // A declined vector scene must never prevent the PNG preview.
}

// Wrap even unbroken file names. Do not squeeze text or clip the ends of the plot.
/** @param {CanvasRenderingContext2D} g
 * @param {string} text
 * @param {number} width */
export function captionLines(g, text, width) {
  const lines = [];
  let line = "";
  for (const word of text.match(/\s+|\S+/g) || []) {
    if (line && g.measureText(line + word).width > width) {
      lines.push(line);
      line = "";
    }
    for (const char of word) {
      if (g.measureText(line + char).width > width) {
        if (!line) throw new RangeError(I18N.t("figure.limit"));
        lines.push(line);
        line = "";
      }
      line += char;
    }
  }
  if (line) lines.push(line);
  return lines;
}

/** Translate the frozen geometry without reading panel state during editing.
 * @param {NonNullable<ReturnType<typeof captureSpectrum>>} source
 * @param {{scale:number, top:number, lines:string[], pad:number, step:number, font:number, paper:string, transparent:boolean, keys?:{text:string, color:number[]|string}[]}} layout
 * @param {Record<string, boolean|number>} [include] */
export function svgScene(source, { scale, top, lines, pad, step, font, paper, transparent, keys = [] }, include = {}) {
  const {title, extra} = source, width = scale*source.width, height = scale*(source.height + top);
  if (width > 16384 || height > 16384 || width * height > 16777216 ||
      source.primitives.length + lines.length + keys.length + 1 > MAX_PRIMITIVES) throw new RangeError();
  const background = transparent ? null : rgb(paper.trim());
  if (!transparent && !background) throw new RangeError();
  const visible = source.primitives.filter((_, i) => {
    if (i < source.axesEnd) return include.axes !== false;
    if (i === source.axesEnd) return include.axisTitles !== false;
    return include.peakLabels !== false || i < source.primitives.length - source.peakCount;
  });
  const primitives = visible.map((/** @type {Bag} */ item) => {
    const { Label, Polyline } = item;
    const move = (/** @type {number[]} */ at) => [at[0]*scale, (at[1] + top + extra)*scale];
    return Label ? {Label:{...Label, at:move(Label.at), size:Label.size*scale}}
      : {Polyline:{...Polyline, points:Polyline.points.map(move), width:Polyline.width*scale}};
  });
  if (include.axisTitles !== false) primitives.push({Label:{...title, at:[title.at[0]*scale, (top+title.at[1])*scale], size:title.size*scale}});
  lines.forEach((text, i) => {
    if (text.trim()) primitives.push({Label:{at:[pad*scale, (pad+step*(i+0.5)+font*0.35)*scale], size:font*scale, color:title.color, text}});
  });
  // Legend lines: the text takes the colour of its trace, one line per wrapped row.
  keys.forEach(({text, color}, i) => {
    const c = typeof color === "string" ? rgb(color) : color;
    if (!c || !text.trim()) return;
    primitives.push({Label:{at:[(pad + 2*font)*scale, (pad+step*(lines.length+i+0.5)+font*0.35)*scale], size:font*scale, color:c, text}});
  });
  return {width, height, background, primitives};
}

/** Draw a scene on a canvas: the same geometry as the SVG with the panel's font, sharp at any scale.
 * @param {CanvasRenderingContext2D} g @param {ReturnType<typeof svgScene>} scene */
export function paintScene(g, {background, primitives}) {
  const css = (/** @type {readonly number[]} */ c) => `rgb(${c.join()})`;
  if (background) {
    g.fillStyle = css(background);
    g.fillRect(0, 0, g.canvas.width, g.canvas.height);
  }
  g.lineJoin = "round";
  for (const {Label, Polyline} of primitives) {
    if (Label) {
      g.font = Label.size + "px system-ui";
      g.textAlign = Label.anchor === "middle" ? "center" : Label.anchor || "start";
      g.fillStyle = css(Label.color);
      g.fillText(Label.text, Label.at[0], Label.at[1]);
    } else {
      g.lineWidth = Polyline.width;
      g.strokeStyle = css(Polyline.color);
      g.beginPath();
      for (const [x, y] of Polyline.points) g.lineTo(x, y);
      g.stroke();
    }
  }
}

/** The files the vector encoders write: type, first bytes and the size the engine never passes.
 * @type {Record<string, {type:string, head:string, limit:number}>} */
export const VECTOR = {
  svg:{type:"image/svg+xml", head:"<svg ", limit:8388608},
  pdf:{type:"application/pdf", head:"%PDF-", limit:8388608},
  pptx:{type:"application/vnd.openxmlformats-officedocument.presentationml.presentation", head:"PK\u0003\u0004", limit:25165824}
};

// The app's RPC returns the core encoder's bytes directly. Only frozen scene JSON
// goes to this local protocol, with no reference to files or to a live panel.
/** @param {string} body @param {string} format a key of VECTOR @param {AbortSignal} signal */
export async function desktopFigure(body, format, signal) {
  if (typeof window === "undefined" || !window.MZLAB_DESKTOP) throw new Error();
  const url = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/rpc" : "mzlab://localhost/rpc";
  const response = await fetch(url, {method:"POST", signal, redirect:"error",
    body:JSON.stringify({op:"lr_figure_" + format, body})});
  if (!response.ok || response.headers.get("content-type") !== "application/octet-stream") throw new Error();
  const data = await response.blob(), {type, head, limit} = VECTOR[format];
  if (data.size > limit || !(await data.slice(0, 8).text()).startsWith(head)) throw new Error();
  return data.slice(0, data.size, type);
}

// A 16.7 Mpixel raster is 64 MiB. The directory adds a few bytes.
const tiffLimit = 67108864 + 65536;

// Frozen straight RGBA8 pixels go to the app as the raw body. The reply is the whole TIFF.
/** @param {Uint8Array<ArrayBuffer>} rgba @param {number} width @param {number} height @param {number} dpi @param {AbortSignal} signal */
export async function desktopTiff(rgba, width, height, dpi, signal) {
  if (typeof window === "undefined" || !window.MZLAB_DESKTOP) throw new Error();
  const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const response = await fetch(`${base}figure/tiff?width=${width}&height=${height}&dpi=${dpi}`,
    {method:"POST", signal, redirect:"error", body:rgba});
  if (!response.ok || response.headers.get("content-type") !== "application/octet-stream") throw new Error();
  const data = await response.blob();
  const head = new Uint8Array(await data.slice(0, 4).arrayBuffer());
  if (data.size > tiffLimit || head.join() !== "73,73,42,0") throw new Error();
  return data.slice(0, data.size, "image/tiff");
}

// Web assets may be newer than the installed app. Probe with an anonymous line,
// never the user's scene. Leave PNG available even if the probe fails. Each
// optional format stays only if its own probe passes.
/** @param {HTMLSelectElement | HTMLInputElement} format @param {HTMLDialogElement} dialog */
export function checkDesktopFormats(format, dialog) {
  const label = format.parentElement, next = label?.nextElementSibling;
  if (!label || !next) return;
  label.remove();
  const controller = new AbortController(), signal = controller.signal;
  dialog.addEventListener("close", () => controller.abort(), {once:true});
  const sample = JSON.stringify({dpi:96, scene:{width:16, height:16, background:null,
    primitives:[{Polyline:{points:[[1,1],[8,8]],width:1,color:[0,0,0]}}]}});
  const option = (/** @type {string} */ value) => format.querySelector(`option[value=${value}]`);
  const probe = async () => {
    const vector = option("svg");
    const drawn = vector && await desktopFigure(sample, "svg", signal).then(() => true, () => false);
    if (!drawn) vector?.remove();
    // Their preview is the SVG.
    for (const kind of ["pptx", "pdf"]) {
      if (option(kind) && !(drawn && await desktopFigure(sample, kind, signal).then(() => true, () => false))) option(kind)?.remove();
    }
    if (option("tiff")) await desktopTiff(new Uint8Array(4), 1, 1, 96, signal).catch(() => option("tiff")?.remove());
    if (dialog.open && (option("svg") || format.querySelectorAll("option").length > 1)) next.before(label);
  };
  return probe().catch(() => {});
}

// This module doubles as the dialog's short-lived encoding worker. Never send
// canvas pixels, live traces or unselected identifiers across the boundary.
if (typeof document === "undefined" && typeof self !== "undefined") {
  const ready = import("./feat-manifesto.js").then(m => m.featModule(new URL("./wasm-feat/", import.meta.url), "figure"));
  /** @param {(write:(offset:number, bytes:Uint8Array)=>void)=>number} run @param {string} type @param {number} limit */
  function collect(run, type, limit) {
    /** @type {BlobPart[]} */
    const chunks = [];
    let written = 0;
    const total = run((offset, bytes) => {
      if (!(bytes.buffer instanceof ArrayBuffer) || offset !== written || written + bytes.length > limit) throw new RangeError();
      chunks.push(new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength)); written += bytes.length;
    });
    if (!written || written !== total) throw new Error();
    return new Blob(chunks, {type});
  }
  /** @param {any} mod @param {string} format @param {string} input */
  const encodeBlob = (mod, format, input) => collect(write => mod["figure_" + format](input, write), VECTOR[format].type, VECTOR[format].limit);
  self.onmessage = async ({data}) => {
    try {
      const mod = await ready;
      if (data.tiff) {
        // The page transfers one frozen raster. Nothing else crosses the boundary.
        const {rgba, width, height, dpi} = data.tiff;
        const tiff = collect(write => mod.figure_tiff(new Uint8Array(rgba), width, height, dpi, write), "image/tiff", tiffLimit);
        self.postMessage({tiff});
        return;
      }
      // SVG is only a visual proxy. Both encoders receive the same immutable input.
      const blob = encodeBlob(mod, "svg", data.input);
      const file = data.format === "svg" ? null : encodeBlob(mod, data.format, data.input);
      self.postMessage({blob, file});
    } catch { self.postMessage(null); }
  };
}
