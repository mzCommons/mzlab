"""Saves a work with the site of a published version, for tests_e2e/e2e_saved_work.py: every later version must open it again.

    python3 tools/saved_work.py SITE VERSION      (SITE: the unpacked site of the release; writes VERSION.zip and VERSION-hr.zip in tests/data/saved_work)

The work holds one file of each maker of tests/data/saved_work/files.zip (invented numbers: the generators tools/*_sintetico.py, tools/wiff_grande.py, crates/mzlab-rawsynth), with types, times,
concentrations, a label, the peaks the program integrates and one window drawn by hand on every trace. `-hr` is the same with the runs of high resolution (files-hr.zip: a Bruker timsTOF folder with its HyStar method): the page keeps them apart from the others. The archive is the copy the page itself writes («Save a copy»). Run it once for each
release, never again for an old one: what counts is what that version wrote."""
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tests_e2e"))
DATA = ROOT / "tests" / "data" / "saved_work"
OPEN = "typeof UPBUSY !== 'undefined' && UPBUSY === 0 && OPENNOW.busy() === 0"

FILL = """async () => {
  const nap = ms => new Promise(r => setTimeout(r, ms)), until = async f => { for (let i = 0; i < 300; i++) { if (f()) return; await nap(100); } throw new Error('not ready: ' + f); };
  const runs = [...new Set(E.files.map(f => f.file.split('#')[0]))];      // the parts of one file share its row of the table
  SAMPLES.apply(E.files.map(f => { const i = runs.indexOf(f.file.split('#')[0]);
    return i % 2 ? { file: f.file, role: 'std', type: 'standard', time: null, conc: 2.5 + i, cunit: 'mg/L' } : { file: f.file, role: 'sample', type: 'sample', time: 7.5 + i, conc: null }; }));
  E.files.forEach(f => { f.vis = true; }); E.files[0].label = 'my name'; renderFileList(); redrawAll();
  for (const kind of new Set(E.files.map(f => f.kind))) { setTab(kind); ensureLayout(); await nap(1000); }      // the panels of every kind of run
  const all = await import(new URL('static/integra-tutti.js', document.baseURI).href);
  for (const p of E.panels.filter(p => ['chrom', 'xic', 'mrm'].includes(p.type))) {
    await until(() => p._a?.sr?.length); await nap(500);
    await all.run(p, undefined, 'run'); p.ints ||= [];
    const mode = PK.bmode; PK.bmode = 0;      // from zero: away from the peak the area above the two ends is nothing and would prove nothing
    for (const s of p._a.sr) p.ints.push(intRec(p, s, s.x[Math.floor(s.x.length * .1)], s.x[Math.floor(s.x.length * .25)]));      // by hand, away from the peak
    PK.bmode = mode;
    draw(p); await until(() => p.ints.every(i => Number.isFinite(i.area)));
  }
  NB.memo = 'a note'; uiSave(true); await nbSave(true);
}"""


def unpack(folder: Path, group: str = "") -> list[Path]:
    """The files of the makers, unpacked in `folder`: what a person drops, a folder as one. `group`: "" or "-hr"."""
    with zipfile.ZipFile(DATA / f"files{group}.zip") as z:
        z.extractall(folder)
    return sorted(folder.iterdir())


def give(pg, paths: list[Path]) -> None:
    """Opens the files: each folder by its own, the others together."""
    loose = [p for p in paths if p.is_file()]
    for group in [[p] for p in paths if p.is_dir()] + ([loose] if loose else []):
        n = pg.evaluate("E.files.length")
        pg.set_input_files("#pickdir" if group[0].is_dir() else "#pick", str(group[0]) if group[0].is_dir() else [str(p) for p in group])
        pg.wait_for_function(f"{OPEN} && E.files.length > {n} && !document.querySelector('dialog[open]')", timeout=60000)
        pg.wait_for_timeout(1500)


def main() -> None:
    import lib
    from lib import free_port
    from playwright.sync_api import sync_playwright

    lib.AUTO_TIMES = False  # the times are the ones given here
    site, version, port = Path(sys.argv[1]), sys.argv[2], free_port()
    srv = subprocess.Popen([sys.executable, str(ROOT / "tests_e2e" / "servi.py"), str(port), str(site)], stderr=subprocess.DEVNULL)
    try:
        with sync_playwright() as p:
            b = p.chromium.launch()
            for group in ("", "-hr"):
                with tempfile.TemporaryDirectory() as tmp:
                    pg = b.new_context(accept_downloads=True, service_workers="block").new_page()
                    pg.goto(f"http://127.0.0.1:{port}/index.html")
                    pg.wait_for_function("window.MZLAB_RUST && window.qqReady", timeout=60000)
                    give(pg, unpack(Path(tmp), group))
                    pg.evaluate(FILL)
                    with pg.expect_download() as d:
                        pg.evaluate("async () => (await import(new URL('static/esporta-dati.js', document.baseURI).href)).run()")
                    d.value.save_as(DATA / f"{version}{group}.zip")
                    print(version + group, pg.evaluate("[MZLAB_VERSION, E.files.map(f => f.file), E.panels.map(p => [p.type, (p.ints || []).length])]"))
    finally:
        srv.terminate()


if __name__ == "__main__":
    main()
