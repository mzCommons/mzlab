"""A maker's file in the page: the size of a `.wiff` with four samples counts once in what Flow says before the start («The files are … MB»), and a workflow of 1.2, which hashed such a file in another
way, is applied without the question «the file differs», while one of a later version still asks. Synthetic `.wiff` (tools/wiff_grande.py)."""
# covers: flow/lazy/flow-web-batch.js, mzlab/web/workflow-files.js, crates/mzlab-core/src/flow
import os, subprocess, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:600]))
tmp = Path(tempfile.mkdtemp(prefix="samples_one_")); subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_grande.py"), str(tmp), "--name", "many", "--samples", "4", "--scans", "300", "--points", "300"], check=True)
pair = [str(tmp / n) for n in ("many.wiff", "many.wiff.scan")]
r = Run(port=free_port(), wd="/tmp/wd_samples_one")
try:
    with sync_playwright() as p:
        pg = r.page(p); wait_for_js(pg, "window.qqReady && window.MZLAB_RUST", 60000)
        pg.set_input_files("#pick", pair); wait_for_js(pg, "E.files.length === 4 && UPBUSY === 0 && OPENNOW.busy() === 0", 90000)
        def size():
            wait_for_js(pg, "window.QTOOLS", 60000); pg.evaluate("async () => { await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate; }")
            rows = pg.evaluate("async () => (await FLOW.batch.preflight(await FLOW.batch.fromData())).groups.map(g => [g.files, g.input_mb])")
            mb = sum(os.path.getsize(f) for f in pair) / 1048576; assert len(rows) == 1 and abs(rows[0][1] - mb) < 0.06, (rows, mb)
        step("four samples of one file: its size once", size)
        def workflow():
            asked = pg.evaluate("""async () => { const f = E.files[0], out = []; window.yesno = async m => { out.push(m); return true; };
              for (const version of ['1.1.0', '9.0.0']) { out.push(version); await WORKFLOW.applyWorkflow({ format: 'mzflow/1', program: { version }, files: [{ name: f.file, sha256: 'f'.repeat(64) }], parameters: {}, operations: [] }); } return out; }""")
            assert asked[:2] == ["1.1.0", "9.0.0"] and len(asked) == 3, asked
        step("a workflow of 1.2 does not say that the file differs, a later one does", workflow)
finally: r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if len(steps) < 2 or any(not s[1].startswith("ok") for s in steps) else 0)
