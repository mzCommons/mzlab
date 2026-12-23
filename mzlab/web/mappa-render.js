// @ts-strict
// @ts-noany
"use strict";
// RT x m/z map, the parts that do not touch the page (classic script, loaded before mappa.js; node loads it with require).
//   splat(v, nrt, nmz, sx, sy)   the «Liscia» look of a zoomed region: every cell spreads its value as a gaussian tent (max, not sum: heights stay those of the
//                                matrix) as wide as the m/z resolution (sy, in bins) and the scan spacing (sx, in bins), so a peak stays one continuous blob
//   ref(v)                       the intensity that gets the top of the colour scale: the 99.5th percentile of the non-zero values (one huge peak does not flatten the rest)
//   index(v, T, diff), image()   the colour of each cell (0..255 of the table) and its picture, one pixel per cell
//   shrink(), draw()             a picture with more cells than screen pixels: each pixel gets its strongest cell (drawImage alone skips whole rows, and an ion with them)
//   snrOf(mz, y, lo, hi)         S/N of each peak: its intensity over the noise of its neighbourhood (median + 1.4826 MAD of the other peaks within a band in m/z)
//   pick(mz, y, o)               which peaks get a m/z label, best first: the active peak, then the best S/N of each band of the visible window, then the best S/N left
(() => {
  const GROUP_DA = 2.5, MAXR = 48;
  /** @param {number} sigma */
  function kernel(sigma) {
    const r = sigma < 0.35 ? 0 : Math.min(MAXR, Math.ceil(3 * sigma)), w = new Float32Array(r + 1);
    for (let d = 0; d <= r; d++) w[d] = r ? Math.exp(-d * d / (2 * sigma * sigma)) : 1;
    return { r, w };
  }
  /** One non-negative matrix, v[i * nmz + j] (i = scan bin, j = m/z bin): scatter from the non-zero cells only (a region is mostly empty).
   * @param {Float32Array} u @param {number} nrt @param {number} nmz @param {{ r: number, w: Float32Array }} kx @param {{ r: number, w: Float32Array }} ky */
  function spread(u, nrt, nmz, kx, ky) {
    let cur = u;
    if (ky.r) {
      const o = new Float32Array(cur.length);
      for (let i = 0; i < nrt; i++) { const b = i * nmz;
        for (let j = 0; j < nmz; j++) { const x = cur[b + j]; if (x <= 0) continue; const a = Math.max(0, j - ky.r), z = Math.min(nmz - 1, j + ky.r);
          for (let k = a; k <= z; k++) { const y = x * ky.w[Math.abs(k - j)]; if (y > o[b + k]) o[b + k] = y; } } }
      cur = o;
    }
    if (kx.r) {
      const o = new Float32Array(cur.length);
      for (let i = 0; i < nrt; i++) { const b = i * nmz, a = Math.max(0, i - kx.r), z = Math.min(nrt - 1, i + kx.r);
        for (let j = 0; j < nmz; j++) { const x = cur[b + j]; if (x <= 0) continue;
          for (let k = a; k <= z; k++) { const y = x * kx.w[Math.abs(k - i)], q = k * nmz + j; if (y > o[q]) o[q] = y; } } }
      cur = o;
    }
    return cur;
  }
  /** @param {Float32Array} v @param {number} nrt @param {number} nmz @param {number} sx sigma in RT bins @param {number} sy sigma in m/z bins */
  function splat(v, nrt, nmz, sx, sy) {
    const kx = kernel(sx), ky = kernel(sy); if (!kx.r && !ky.r) return v;
    let neg = false; for (let i = 0; i < v.length && !neg; i++) if (v[i] < 0) neg = true;
    if (!neg) return spread(v, nrt, nmz, kx, ky);
    // a difference A − B: the two signs spread apart, the larger wins in each cell
    const p = new Float32Array(v.length), n = new Float32Array(v.length);
    for (let i = 0; i < v.length; i++) { if (v[i] > 0) p[i] = v[i]; else n[i] = -v[i]; }
    const P = spread(p, nrt, nmz, kx, ky), N = spread(n, nrt, nmz, kx, ky), o = new Float32Array(v.length);
    for (let i = 0; i < v.length; i++) o[i] = P[i] >= N[i] ? P[i] : -N[i];
    return o;
  }
  const med = (/** @type {ArrayLike<number>} */ a) => { const s = Float64Array.from(a).sort(), n = s.length; return n % 2 ? s[(n - 1) >> 1] : (s[n / 2 - 1] + s[n / 2]) / 2; };
  /** Level of the noise of a list of intensities: median + 1.4826 MAD (the typical height of a noise peak, robust to a few real ones). @param {ArrayLike<number>} a */
  function level(a) {
    const m = med(a), d = new Float64Array(a.length); for (let i = 0; i < a.length; i++) d[i] = Math.abs(a[i] - m);
    return m + 1.4826 * med(d);
  }
  /**
   * @param {ArrayLike<number>} mz @param {ArrayLike<number>} y  peaks (any order; intensities by absolute value)
   * @param {number} lo @param {number} hi  the visible m/z window (only these peaks are scored)
   * @param {{band?: number}} [o] band: half width in Da of the neighbourhood (default: a quarter of the window, at least 15 Da)
   * @returns {{ i: number, snr: number, noise: number }[]} one per visible peak, in the order of the input
   */
  function snrOf(mz, y, lo, hi, o = {}) {
    const n = mz.length, idx = Array.from({ length: n }, (_, i) => i).sort((a, b) => mz[a] - mz[b]), m = idx.map(i => mz[i]), v = idx.map(i => Math.abs(y[i]));
    const H = o.band || Math.max(15, (hi - lo) / 4), MIN = 6; let gmax = 0; for (const x of v) if (x > gmax) gmax = x;
    const floor = Math.max(gmax * 1e-4, 1e-12), wide = level(v.length >= MIN ? v : [gmax * 0.02]);
    const lb = (/** @type {number} */ x) => { let a = 0, b = n; while (a < b) { const h = (a + b) >> 1; if (m[h] < x) a = h + 1; else b = h; } return a; };
    // The band of a peak is the window [a, z) without the peaks within GROUP_DA of it. Its edges only move forward from one peak to the next, so the
    // band is kept as a sorted array that gains and loses a few values per peak (the noise needs its median and the median of the distances to it).
    const sorted = new Float64Array(n), inc = new Uint8Array(n); let size = 0, a0 = 0, z0 = 0, g0 = 0, h0 = 0;
    const at = (/** @type {number} */ x) => { let a = 0, b = size; while (a < b) { const h = (a + b) >> 1; if (sorted[h] < x) a = h + 1; else b = h; } return a; };
    const toggle = (/** @type {number} */ j) => {
      const p = at(v[j]);
      if (inc[j]) { sorted.copyWithin(p, p + 1, size); size--; } else { sorted.copyWithin(p + 1, p, size); sorted[p] = v[j]; size++; }
      inc[j] ^= 1;
    };
    const sync = (/** @type {number} */ j, /** @type {number} */ a, /** @type {number} */ z, /** @type {number} */ g, /** @type {number} */ h) => { if ((j >= a && j < z && !(j >= g && j < h)) !== !!inc[j]) toggle(j); };
    // k-th smallest (0-based) of the distances to `med`: the values below it, nearest first, and the values above it, nearest first, are two sorted lists
    const dist = (/** @type {number} */ med, /** @type {number} */ p, /** @type {number} */ k) => {
      let lo = Math.max(0, k + 1 - (size - p)), hi = Math.min(k + 1, p);       // how many of the k + 1 smallest come from the lower side
      while (lo < hi) {
        const t = (lo + hi) >> 1, dl = med - sorted[p - 1 - t], ur = sorted[p + k - t] - med;      // lower t-th against the upper one that would follow it
        if (dl <= ur) lo = t + 1; else hi = t;
      }
      const t = lo, c = t > 0 ? med - sorted[p - t] : -Infinity, d = k + 1 - t > 0 ? sorted[p + k - t] - med : -Infinity;
      return Math.max(c, d);
    };
    /** @type {{ i: number, snr: number, noise: number }[]} */ const out = [];
    for (let k = 0; k < n; k++) {
      if (m[k] < lo || m[k] > hi) continue;
      const a = lb(m[k] - H), z = lb(m[k] + H + 1e-9);
      let g = k, h = k + 1; while (g > 0 && Math.abs(m[g - 1] - m[k]) <= GROUP_DA) g--; while (h < n && Math.abs(m[h] - m[k]) <= GROUP_DA) h++;     // the peak and its isotopes are not noise
      for (let j = Math.min(a0, a); j < Math.max(a0, a); j++) sync(j, a, z, g, h);
      for (let j = Math.min(z0, z); j < Math.max(z0, z); j++) sync(j, a, z, g, h);
      for (let j = Math.min(g0, g); j < Math.max(g0, g); j++) sync(j, a, z, g, h);
      for (let j = Math.min(h0, h); j < Math.max(h0, h); j++) sync(j, a, z, g, h);
      a0 = a; z0 = z; g0 = g; h0 = h;
      let noise = wide;
      if (size >= MIN) {
        const med = size % 2 ? sorted[(size - 1) >> 1] : (sorted[size / 2 - 1] + sorted[size / 2]) / 2;
        let p = at(med); while (p < size && sorted[p] <= med) p++;               // values <= med are the lower side
        const mad = size % 2 ? dist(med, p, (size - 1) >> 1) : (dist(med, p, size / 2 - 1) + dist(med, p, size / 2)) / 2;
        noise = med + 1.4826 * mad;
      }
      out.push({ i: idx[k], snr: v[k] / Math.max(noise, floor), noise: Math.max(noise, floor) });
    }
    return out;
  }
  /**
   * @param {ArrayLike<number>} mz @param {ArrayLike<number>} y
   * @param {{ lo: number, hi: number, bands?: number, quota?: number, minSnr?: number, act?: [number, number] | null, strategy?: "bands" | "snr" | "abs", band?: number }} o
   *   strategy bands (default): the active peak, the best `quota` of each of `bands` equal slices of [lo, hi], then the best S/N left; snr: best S/N only; abs: the old rule
   *   (intensity over 5 % of the highest). Peaks under minSnr are never picked. A peak with a more intense one within GROUP_DA is an isotope: not picked.
   * @returns {{ i: number, snr: number, noise: number, act?: boolean }[] & { all: { i: number, snr: number, noise: number }[] }} candidates, best first (`all`: the S/N of every visible peak): the caller draws them in order until they fit
   */
  function pick(mz, y, o) {
    const { lo, hi } = o, strategy = o.strategy || "bands", bands = Math.max(1, o.bands || 4), quota = o.quota || 1, minSnr = o.minSnr ?? 5, ab = (/** @type {number} */ i) => Math.abs(y[i]);
    const all = snrOf(mz, y, lo, hi, o), by = all.slice().sort((a, b) => ab(b.i) - ab(a.i)), seen = /** @type {number[]} */ ([]), keep = /** @type {typeof all} */ ([]);
    // the highest of each group of peaks
    // (seen: the m/z of the kept peaks, sorted: only the two neighbours of a peak can be within GROUP_DA)
    for (const c of by) {
      const x = mz[c.i]; let a = 0, b = seen.length; while (a < b) { const h = (a + b) >> 1; if (seen[h] < x) a = h + 1; else b = h; }
      if ((a < seen.length && Math.abs(seen[a] - x) <= GROUP_DA) || (a > 0 && Math.abs(seen[a - 1] - x) <= GROUP_DA)) continue;
      seen.splice(a, 0, x); keep.push(c);
    }
    let top = 0; for (const c of by) { top = Math.max(top, ab(c.i)); break; }
    /** @type {typeof keep} */ let ord;
    if (strategy === "abs") ord = keep.filter(c => ab(c.i) >= top * 0.05);
    else {
      const ok = keep.filter(c => c.snr >= minSnr).sort((a, b) => b.snr - a.snr);
      if (strategy === "snr") ord = ok;
      else {
        const w = (hi - lo) / bands || 1, first = /** @type {typeof all} */ ([]), per = new Array(bands).fill(0);
        for (const c of ok) { const b = Math.min(bands - 1, Math.max(0, Math.floor((mz[c.i] - lo) / w))); if (per[b] < quota) { per[b]++; first.push(c); } }
        ord = first.concat(ok.filter(c => !first.includes(c)));
      }
    }
    // the peak of the XIC / sight is always labelled, first
    if (o.act) {
      let best = -1; for (const c of all) if (mz[c.i] >= o.act[0] && mz[c.i] <= o.act[1] && (best < 0 || ab(c.i) > ab(all[best].i))) best = all.indexOf(c);
      if (best >= 0) ord = /** @type {any[]} */ ([{ ...all[best], act: true }]).concat(ord.filter(c => c.i !== all[best].i));
    }
    return Object.assign(ord, { all });
  }
  /** The top of the colour scale: the 99.5th percentile of the values (of their size; with `up`, of the positive ones only). @param {ArrayLike<number>} v @param {boolean} [up] @returns {number} */
  function ref(v, up) {
    const nz = []; for (let i = 0; i < v.length; i++) { const a = up ? v[i] : Math.abs(v[i]); if (a > 0) nz.push(a); }
    const n = Math.min(nz.length, 10000), samp = new Float64Array(n), s = nz.length / (n || 1); for (let i = 0; i < n; i++) samp[i] = nz[Math.floor(i * s)];
    samp.sort();
    return n ? samp[Math.min(n - 1, Math.floor(n * 0.995))] : 1;
  }
  /** Place of every cell in the colour table; a difference has its zero at the middle. @param {ArrayLike<number>} v @param {(x: number) => number} T @param {boolean} diff */
  function index(v, T, diff) {
    const q = new Uint8Array(v.length);
    for (let i = 0; i < v.length; i++) { const t = T(v[i]); q[i] = diff ? Math.round(127.5 + Math.sign(-v[i]) * t * 127.5) : Math.round(t * 255); }
    return q;
  }
  /** High m/z at the top, one pixel per cell. @param {Uint8Array} q @param {number} nrt @param {number} nmz @param {Uint8ClampedArray | Uint8Array} tab RGBA, 256 colours */
  function image(q, nrt, nmz, tab) {
    const off = document.createElement("canvas"); off.width = nrt; off.height = nmz;
    const ctx = /** @type {CanvasRenderingContext2D} */ (off.getContext("2d")), d = ctx.createImageData(nrt, nmz);
    // one 32-bit write per pixel, the same bytes as the table
    const px = new Uint32Array(d.data.buffer), tab32 = new Uint32Array(tab.buffer, tab.byteOffset, 256);
    for (let i = 0; i < nrt; i++) for (let j = 0; j < nmz; j++) px[(nmz - 1 - j) * nrt + i] = tab32[q[i * nmz + j]];
    ctx.putImageData(d, 0, 0); return off;
  }
  /** One axis: the cells [s, s + len) on `px` screen pixels. Fewer pixels than cells: every cell goes to the pixel under its centre, no cell is left out.
   * @param {number} s @param {number} len @param {number} n @param {number} px */
  function axis(s, len, n, px) {
    const a = Math.min(n - 1, Math.floor(s + 1e-6)), z = Math.max(a + 1, Math.min(n, Math.ceil(s + len - 1e-6))), few = px < len, m = few ? Math.max(1, Math.floor(px)) : z - a, to = new Int32Array(z - a);
    for (let c = a; c < z; c++) to[c - a] = few ? Math.min(m - 1, Math.max(0, Math.floor((c + 0.5 - s) / len * m))) : c - a;
    return { a, z, m, to, s: few ? 0 : s - a, len: few ? m : len, few };
  }
  /** The strongest cell of each pixel (for a difference the farthest from zero). @param {Uint8Array} q @param {number} nmz @param {boolean} diff
   * @param {ReturnType<typeof axis>} x scans @param {ReturnType<typeof axis>} y rows from the top (high m/z first) */
  function shrink(q, nmz, diff, x, y) {
    const o = new Uint8Array(x.m * y.m); if (diff) o.fill(128);
    for (let i = x.a; i < x.z; i++) for (let r = y.a, b = x.to[i - x.a] * y.m; r < y.z; r++) {
      const c = q[i * nmz + nmz - 1 - r], k = b + y.m - 1 - y.to[r - y.a];
      if (diff ? Math.abs(2 * c - 255) > Math.abs(2 * o[k] - 255) : c > o[k]) o[k] = c;
    }
    return o;
  }
  /** Draws the part [sx, sy, sw, sh] (cells, from the top left) of a picture on [dx, dy, dw, dh]. The last reduced picture is kept: a redraw of the same view costs nothing.
   * @param {CanvasRenderingContext2D} g @param {{ off: HTMLCanvasElement, q: Uint8Array, few?: { key: string, off: HTMLCanvasElement } }} R @param {Uint8ClampedArray | Uint8Array} tab @param {boolean} diff
   * @param {[number, number, number, number]} src @param {[number, number, number, number]} dst */
  function draw(g, R, tab, diff, src, dst) {
    const nrt = R.off.width, nmz = R.off.height, t = g.getTransform();
    // only the part inside the grid, as drawImage does
    const cut = (/** @type {number} */ s, /** @type {number} */ l, /** @type {number} */ n, /** @type {number} */ d, /** @type {number} */ dl) => { const a = Math.max(0, s), b = Math.min(n, s + l); return [a, b - a, d + (a - s) / l * dl, (b - a) / l * dl]; };
    const [sx, sw, dx, dw] = cut(src[0], src[2], nrt, dst[0], dst[2]), [sy, sh, dy, dh] = cut(src[1], src[3], nmz, dst[1], dst[3]);
    if (!(sw > 0 && sh > 0)) return;
    const x = axis(sx, sw, nrt, dw * Math.abs(t.a)), y = axis(sy, sh, nmz, dh * Math.abs(t.d));
    if (!x.few && !y.few) { g.drawImage(R.off, sx, sy, sw, sh, dx, dy, dw, dh); return; }
    const key = [sx, sw, x.m, sy, sh, y.m].join("|");
    if (R.few?.key !== key) R.few = { key, off: image(shrink(R.q, nmz, diff, x, y), x.m, y.m, tab) };
    g.drawImage(R.few.off, x.s, y.s, x.len, y.len, dx, dy, dw, dh);
  }
  const MAPREND = { splat, snrOf, pick, ref, index, image, axis, shrink, draw, GROUP_DA };
  if (typeof window !== "undefined") /** @type {any} */ (window).MAPREND = MAPREND;
  if (typeof module !== "undefined") module.exports = MAPREND;
})();
