"""PERF-WEB10: the array helpers of grafici.js, the allocation-free paths of liste.js give the numbers they always gave (the Savitzky-Golay filter now lives in Rust: crates/mzlab-core/tests/peakq_lr_parity.rs).

The old code (Math.max(...a), find().some(), clamp in the inner loop, regex count of ; and ,) is copied below as the reference."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
WEB = ROOT / "mzlab" / "web"
NODE = shutil.which("node")
pytestmark = pytest.mark.skipif(not NODE, reason="node not available")

PRELUDE = r"""
const fs = require('fs');
const web = process.argv[1];
globalThis.NOMI = require(web + '/nomi.js');
// the helpers of numeri.js, evaluated alone
const gsrc = fs.readFileSync(web + '/numeri.js', 'utf8');
const H = new Function(gsrc + '; return { maxOf, minOf, maxAbs, lowerIdx, spanOf, b64F32 };')();
let seed = 12345; const rnd = () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;
"""


def run(body):
    p = subprocess.run([NODE, "-e", PRELUDE + body, str(WEB)], capture_output=True, text=True, timeout=120)
    assert p.returncode == 0, p.stderr
    return json.loads(p.stdout.strip().splitlines()[-1])


def test_helpers_big_arrays_and_nan():
    r = run(r"""
const big = new Array(200000).fill(0).map((_, i) => i * 0.5), out = {};
try { Math.max(...big); out.spreadThrows = false; } catch (e) { out.spreadThrows = e instanceof RangeError; }
out.max = H.maxOf(big); out.min = H.minOf(big, 7); out.empty = [H.maxOf([]), H.minOf([]), H.maxOf([], 1e-9), H.maxAbs([], 1e-9)];
out.nan = [H.maxOf([1, NaN, 3]), H.minOf([NaN, 1]), H.maxAbs([1, NaN])].map(v => v !== v);
out.typed = [H.maxOf(new Float32Array([1, 5, 2])), H.maxAbs(new Float64Array([-9, 3]), 1e-9)];
// spanOf holds every index of the window, for ascending and for shuffled arrays
let ok = true;
for (let t = 0; t < 300; t++) {
  const n = 1 + Math.floor(rnd() * 60), a = Array.from({ length: n }, () => Math.round(rnd() * 100) / 4);
  if (t % 2) a.sort((p, q) => p - q);
  const lo = rnd() * 25, hi = lo + rnd() * 10, [i0, i1] = H.spanOf(a, lo, hi);
  for (let i = 0; i < n; i++) if (a[i] >= lo && a[i] <= hi && !(i >= i0 && i < i1)) ok = false;
  if (t % 2 && !(i1 - i0 <= a.filter(v => v >= lo && v <= hi).length)) ok = false;   // ascending: nothing outside the window is visited
}
out.span = ok;
console.log(JSON.stringify(out));
""")
    assert r["spreadThrows"] is True
    assert r["max"] == 99999.5 and r["min"] == 0
    assert r["empty"] == [None, None, 1e-9, 1e-9]
    assert r["nan"] == [True, True, True]
    assert r["typed"] == [5, 9]
    assert r["span"] is True


def test_lists_series_hasmatch_csv_equal_to_the_old_code():
    r = run(r"""
globalThis.I18N = { lang: 'en', t: (k, p) => (p && p.name !== undefined ? p.name + ' n=' + p.n : k) };
const L = require(web + '/liste.js');
const items = [];
for (let i = 0; i < 4000; i++) {
  const s = i % 3 === 0 ? { id: 'ser' + (i % 7), n: Math.floor(rnd() * 12) } : null;
  items.push({ id: 'e' + i, name: 'n' + i + (s ? ' n=' + s.n : '') + ' (x)', mz: 100 + rnd() * 900, pol: [0, 1, -1][i % 3], adduct: '[M+H]+', series: s });
}
const idx = L.buildIndex([{ id: 'keller', name: 'K', items: items.slice(0, 2000) }, { id: 'usr', name: 'U', items: items.slice(2000) }]);
// old seriesRuns, byte for byte
function oldRuns(idx, pol, mzs, ppm, minRun = 3) {
  const found = new Map();
  mzs.forEach(m => L.find(idx, pol, m, ppm).forEach(it => {
    if (it.series && it.series.n != null) { const k = it.list + ':' + it.series.id; if (!found.has(k)) found.set(k, new Map()); found.get(k).set(it.series.n, it); }
  }));
  const out = new Map();
  found.forEach((byN, k) => {
    const ns = [...byN.keys()].sort((a, b) => a - b); let i = 0;
    while (i < ns.length) { let j = i; while (j + 1 < ns.length && ns[j + 1] === ns[j] + 1) j++;
      if (j - i + 1 >= minRun) { const nm = byN.get(ns[i]).name.replace(/ n=\d+$/, '').split(' (')[0]; const txt = `serie ${nm} (n = ${ns[i]}-${ns[j]})`; for (let q = i; q <= j; q++) out.set(k + '#' + ns[q], txt); }
      i = j + 1; }
  });
  return out;
}
let runsEq = true, hasEq = true, nonEmpty = 0;
for (let t = 0; t < 60; t++) {
  const mzs = Array.from({ length: 1000 }, () => (t % 2 ? items[Math.floor(rnd() * items.length)].mz + (rnd() - 0.5) * 1e-3 : 100 + rnd() * 900));
  const pol = ['positive', 'negative', null][t % 3], ppm = [2, 5, 50, 3000][t % 4];
  const a = [...oldRuns(idx, pol, mzs, ppm)].join('|'), b = [...L.seriesRuns(idx, pol, mzs, ppm)].join('|');
  if (a !== b) runsEq = false; if (b) nonEmpty++;
  for (const m of mzs.slice(0, 200)) if (L.find(idx, pol, m, ppm).some(x => x.list === 'keller') !== L.hasMatch(idx, pol, m, ppm, 'keller')) hasEq = false;
}
const out = { runsEq, hasEq, nonEmpty: nonEmpty > 5 };
console.log(JSON.stringify(out));
""")
    assert r["runsEq"] and r["hasEq"] and r["nonEmpty"]


def test_bufpool_best_fit_and_caps_over_200_mixed_requests():
    src = (WEB / "bufpool.js").as_uri()
    p = subprocess.run([NODE, "--input-type=module", "-e", f"""
import {{ createBufPool }} from {src!r};
let seed = 7; const rnd = () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;
const pool = createBufPool(8, 4 << 20), held = [], out = {{ bad: 0, maxBytes: 0, maxCount: 0, served: 0, reused: 0 }};
for (let r = 0; r < 200; r++) {{
  const len = 1 + Math.floor(rnd() ** 3 * 400000);                       // 8 B .. 3.2 MB, mostly small
  const before = [pool.size, pool.bytes];
  const a = pool.take(len);
  if (a.length !== len || a.buffer.byteLength < len * 8) out.bad++;
  if (pool.size < before[0]) out.reused++;
  out.served++; held.push(a.buffer);
  if (r % 3 === 2) pool.give(held.splice(0, 3));                          // the page hands buffers back in groups
  out.maxBytes = Math.max(out.maxBytes, pool.bytes); out.maxCount = Math.max(out.maxCount, pool.size);
}}
// best fit: with 100 KB, 1 MB and 200 KB buffers pooled, a request of 150 KB takes the 200 KB one
const q = createBufPool(8, 64 << 20); q.give([new ArrayBuffer(100000), new ArrayBuffer(1000000), new ArrayBuffer(200000)]);
out.best = q.take(18000).buffer.byteLength;                            // 144 000 B
out.left = [q.size, q.bytes];
const big = createBufPool(8, 1000); big.give([new ArrayBuffer(5000)]); out.bigKept = big.size;
console.log(JSON.stringify(out));
"""], capture_output=True, text=True, timeout=60)
    assert p.returncode == 0, p.stderr
    r = json.loads(p.stdout.strip().splitlines()[-1])
    assert r["bad"] == 0 and r["served"] == 200 and r["reused"] > 0
    assert r["maxCount"] <= 8 and r["maxBytes"] <= 4 << 20
    assert r["best"] == 200000 and r["left"] == [2, 1100000]
    assert r["bigKept"] == 0


def test_map_payload_decoding_and_corrupt_payload_error():
    r = run(r"""
global.atob = s => Buffer.from(s, 'base64').toString('latin1');
const f = new Float32Array([1.5, -2, 0, 1e9]), b64 = Buffer.from(f.buffer).toString('base64'), out = {};
out.same = Array.from(H.b64F32(b64, 4)).join() === Array.from(f).join() && H.b64F32(b64) instanceof Float32Array;
const msg = fn => { try { fn(); return null; } catch (e) { return e instanceof Error ? e.message : 'not an Error'; } };
out.badLen = msg(() => H.b64F32(Buffer.from([1, 2, 3, 4, 5]).toString('base64')));
out.badCount = msg(() => H.b64F32(b64, 5));
global.atob = () => { throw new DOMException('bad', 'InvalidCharacterError'); };
out.notB64 = msg(() => H.b64F32('%%%'));
console.log(JSON.stringify(out));
""")
    assert r["same"] is True
    assert "multiple of 4" in r["badLen"] and "expected 5" in r["badCount"] and "not base64" in r["notB64"]


def test_spread_replacements_match_math_max_min_and_survive_200000_values():
    r = run(r"""
const big = Array.from({ length: 200000 }, (_, i) => Math.sin(i) * 1000), out = {};
try { Math.max(...big); out.oldThrows = false; } catch (e) { out.oldThrows = e instanceof RangeError; }
out.same = H.maxOf(big) === big.reduce((m, v) => v > m ? v : m, -Infinity) && H.minOf(big) === big.reduce((m, v) => v < m ? v : m, Infinity);
// the same answer as the spread for every kind of input the page can hold: empty, NaN, undefined, null, strings, extra seed values
const cases = [[], [3], [1, 2, 3], [-1, -5], [1, NaN, 3], [NaN], [undefined, 1], [null, -1], ['4', 2], [Infinity, 1], [-Infinity], [0, -0]];
out.bad = [];
for (const a of cases) for (const s of [undefined, 0, 520, -7]) {
  const hi = s === undefined ? Math.max(...a) : Math.max(s, ...a), lo = s === undefined ? Math.min(...a) : Math.min(s, ...a);
  const h2 = s === undefined ? H.maxOf(a) : H.maxOf(a, s), l2 = s === undefined ? H.minOf(a) : H.minOf(a, s);
  if (!Object.is(hi, h2) && !(hi === 0 && h2 === 0)) out.bad.push(['max', a, s, hi, h2]);
  if (!Object.is(lo, l2) && !(lo === 0 && l2 === 0)) out.bad.push(['min', a, s, lo, l2]);
}
console.log(JSON.stringify(out));
""")
    assert r["oldThrows"] is True and r["same"] is True
    assert r["bad"] == []


def test_no_spread_extremes_left_in_the_data_files():
    """Math.max(...a) / Math.min(...a) overflow the call stack on a big array: only the files that node tests or stand-alone pages load without numeri.js, and bounded UI lists, may still use them."""
    import re
    allowed = {"calc-qui.js", "samples.js", "fair.js", "layout.js", "msngrafo-vista.js", "xlsx.js", "draw.js", "parentesi.js", "tour-draw.js", "infusione-grafo.js", "infusione-grafo-regole.js", "libreria-worker.js", "numeri.js"}
    rx = re.compile(r"Math\.(?:max|min)\([^()]*\.\.\.")
    bad = [f.name for f in WEB.glob("*.js") if f.name not in allowed and not f.name.startswith("mappa") and rx.search(f.read_text(encoding="utf-8"))]
    assert bad == []
