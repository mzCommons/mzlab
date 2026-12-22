"""The labels of the intensity ticks (tickFmt) and the sample under the pointer (sampleAt) of mzlab/web/numeri.js."""
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


def check(code):
    subprocess.run(["node", "-e", 'const assert = require("node:assert/strict"), {tickFmt, sampleAt} = require("./numeri.js");' + code], cwd=WEB, text=True, check=True)


def test_ticks_keep_the_digits_their_step_needs():
    check("""
    const lab = (...t) => t.map(tickFmt(t)).join(" ");
    assert.equal(lab(0, 2e6, 4e6), "0 2.0e+6 4.0e+6");          // the short form, unless it is not enough
    assert.equal(lab(1e7, 1.01e7, 1.02e7), "1.00e+7 1.01e+7 1.02e+7");
    assert.equal(lab(1.0005e7, 1.001e7), "1.0005e+7 1.0010e+7");
    assert.equal(lab(1234, 1235, 1236), "1234 1235 1236");
    assert.equal(lab(-0.5, 0, 0.5), "-0.5 0 0.5");
    assert.equal(lab(12300), "1.23e+4");
    assert.equal(lab(), "");
    for (const [base, step] of [[1e7, 5e4], [3e5, 2e2], [99, 0.05], [2e-3, 5e-6]]) {
        const t = Array.from({length: 9}, (_, i) => +(base + i * step).toFixed(10)), s = t.map(tickFmt(t));
        assert.equal(new Set(s).size, 9, s.join());
        s.forEach((v, i) => assert.ok(Math.abs(v - t[i]) <= step * 1e-3, v + " for " + t[i]));
    }
    """)


def test_a_run_that_is_over_has_no_sample_under_the_pointer():
    check("""
    const xs = [1, 1.1, 1.2, 1.3];
    assert.equal(sampleAt(xs, 1.12), 1);
    assert.equal(sampleAt(xs, 1.35), 3);        // within one step of the last scan
    assert.equal(sampleAt(xs, 1.45), -1);
    assert.equal(sampleAt(xs, 0.95), 0);
    assert.equal(sampleAt(xs, 0.8), -1);
    assert.equal(sampleAt([2], 9), 0);          // a single point has no step
    """)


def test_a_zoomed_line_reaches_both_edges():
    subprocess.run(["node", "--input-type=module"], cwd=WEB, text=True, check=True, input="""
    import assert from "node:assert/strict";
    import { readFileSync } from "node:fs";
    const { rawLine, smoothLine, crossing } = await import("data:text/javascript," + encodeURIComponent(readFileSync("decima.js", "utf8")));
    const x = [0, 1, 2, 3], y = [0, 10, 30, 10], id = v => 100 * v, V = v => -v;
    for (const line of [rawLine, smoothLine]) {
        assert.deepEqual(line(x, y, 1.2, 1.6, id, V).v, [120, -14, 160, -22]);          // no scan inside
        const v = line(x, y, 0.5, 2.5, id, V).v;
        assert.deepEqual([...v.slice(0, 2), ...v.slice(-2)], [50, -5, 250, -20]);
        const all = line(x, y, -1, 4, id, V).v;                                           // nothing is drawn outside the run
        assert.deepEqual([all[0], all.at(-2)], [0, 300]);
    }
    assert.equal(crossing(x, y, 1.5), 20);
    assert.ok([crossing(x, y, 2), crossing(x, y, -1), crossing(x, y, 9)].every(Number.isNaN));
    """)
