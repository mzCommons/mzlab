"""Library changes of a Flow result (`library-revision/1`; flow/lazy/flow-button-library.js): a run of two demo files with a library made of its own spectra is compared with a new version of it.
The file the page saves is the one of `mzlab-cli flow report --lib` on the saved result, the run stays the same, and in a browser without the raw files the page says to open them.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_library_revision.py"""
# covers: flow/lazy/flow-button-library.js, flow/lazy/flow-button-package.js, flow/lazy/worker-flow-package.js, flow/lazy/flow-web-batch.js, flow/lazy/flow-button-reports.js
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib
from lib_flow import add_library  # noqa: E402
from cli_cmd import cli_command

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-attributio-wasm"); sys.exit(0)

RAW = [ROOT / "mzlab" / "web" / "esempi" / n for n in ("HRMS-0min.mzML", "HRMS-10min.mzML")]
FIRST = "NAME: Invented A\nPRECURSORMZ: 315.1483\nPRECURSORTYPE: [M+H]+\nIONMODE: Positive\nNum Peaks: 3\n120.05 100\n200.10 60\n315.1483 20\n\n"


def built(tmp):
    site = tmp / "site"
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm
    add_wasm(site)
    lib.build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))
    return site


def opened(browser, url, files=(), **more):
    """A browser with a storage of its own, on the Flow page, with `files` open in Data."""
    page = browser.new_context(**{"viewport": {"width": 1280, "height": 800}, "reduced_motion": "reduce", **more}).new_page()
    page.set_default_timeout(120000)
    page.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
    page.goto(url)
    page.wait_for_selector("#drop", state="attached")
    if files:
        page.set_input_files("#pick", [str(f) for f in files])
        page.wait_for_function("(n) => typeof E !== 'undefined' && E.files && E.files.length >= n", arg=len(files))
    page.locator("#flow-start").click()
    if files:
        page.get_by_label("All signals").check()   # the example files propose their molecule
    return page


def text_file(name, text):
    return {"name": name, "mimeType": "text/plain", "buffer": text.encode()}


def run(page, library):
    """Starts a run with `library` and waits for its table."""
    start = page.locator("#flow-review").get_by_role("button", name="Start", exact=True)
    expect(start).to_be_enabled(timeout=120000)
    page.get_by_role("tab", name="Identify").click()
    page.wait_for_function("() => !!window.LIB")      # one library at a time: the one of an earlier run goes
    page.evaluate("async () => { for (const l of (await LIB.call('list')).libs) await LIB.call('remove', { id: l.id }); }")
    add_library(page, library, "lib.mgf" if "BEGIN" in library else "lib.msp")
    expect(page.get_by_role("tab", name="Identify")).to_contain_text("1 librar")
    expect(start).to_be_enabled(timeout=120000)
    start.click()
    expect(page.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000)


def saved(page, name, tab="Export"):
    page.get_by_role("tab", name=tab).click()
    with page.expect_download() as d:
        page.get_by_role("button", name=name).click()
    return Path(d.value.path()).read_bytes()


def changes(page):
    """Opens the report and gives its part of the page."""
    page.get_by_text("Optional reports", exact=True).last.click()
    page.get_by_role("checkbox", name="Library changes").check()
    page.get_by_role("button", name="Run selected reports").click()
    part = page.locator("#flow-review section").filter(has=page.get_by_role("heading", name="Library changes"))
    expect(part.get_by_label("New library")).to_be_visible(timeout=120000)
    return part


def check(browser, url, tmp):
    errors = []
    page = opened(browser, url, RAW)
    page.on("pageerror", lambda e: errors.append(str(e)))
    run(page, FIRST)
    blocks = [b for b in saved(page, "Save MS2 spectra (.mgf)", "Identify").decode().split("END IONS") if "PEPMASS" in b]
    assert len(blocks) >= 3, "the demo files have no spectra for a library"
    # the library of the run: its own spectra under invented names
    record = [re.sub(r"\n(FEATURE_ID|SCANS|TITLE|NAME)=[^\n]*", "", "\n" + b.strip()).strip().replace("BEGIN IONS", f"BEGIN IONS\nNAME=Invented {n}") + "\nEND IONS\n" for n, b in enumerate(blocks)]
    page.get_by_role("button", name="New run").click()
    run(page, "\n".join(record))
    package = saved(page, "Save result")
    (tmp / "run.flowpkg").write_bytes(package)

    # one record withdrawn, one twice under another name
    new = "\n".join([*record[:-1], record[0].replace("Invented 0", "Invented twin")])
    (tmp / "new.mgf").write_text(new)
    part = changes(page)
    part.get_by_label("New library").set_input_files(text_file("new.mgf", new))
    expect(part.get_by_role("button", name="Save library revision JSON")).to_be_visible(timeout=120000)
    expect(part).to_contain_text("1 gained")
    expect(part).to_contain_text("1 lost")
    expect(part.get_by_role("region", name="Changed candidates")).to_contain_text("Invented twin")
    expect(part.get_by_role("region", name="Changed candidates")).to_contain_text("new tie for the first place")
    with page.expect_download() as d:
        part.get_by_role("button", name="Save library revision JSON").click()
    got = Path(d.value.path()).read_bytes()
    assert d.value.suggested_filename == "library-revision.json"
    asked = ["flow", "report", tmp / "run.flowpkg", "--lib", tmp / "new.mgf", "--in", *RAW[:1], "--in", *RAW[1:]]
    cli = subprocess.run([*cli_command(), *map(str, asked)], cwd=ROOT, capture_output=True)
    assert cli.returncode == 0, cli.stderr[-900:]
    assert got + b"\n" == cli.stdout, (got[:300], cli.stdout[:300])
    assert json.loads(got)["search"]["baseline"] == "archived"
    assert saved(page, "Save result") == package, "the comparison changed the run"

    # the same library in another order changes nothing
    part.get_by_label("New library").set_input_files(text_file("same.mgf", "\n".join(reversed(record))))
    expect(part.get_by_text(re.compile(r"^\d+ stable$"))).to_be_visible(timeout=120000)
    expect(part.get_by_role("region", name="Changed candidates")).to_have_count(0)
    page.context.close()

    # a saved result where the raw files are not open, on a tablet
    other = opened(browser, url, viewport={"width": 768, "height": 1024}, has_touch=True)
    other.on("pageerror", lambda e: errors.append(str(e)))
    other.locator("#flow-open-file").set_input_files({"name": "kept.flowpkg", "mimeType": "application/octet-stream", "buffer": package})
    expect(other.locator("#flow-review tbody tr").first).to_be_visible(timeout=120000)
    part = changes(other)
    part.get_by_label("New library").set_input_files(text_file("new.mgf", new))
    expect(part.get_by_role("status").first).to_contain_text("Open its files in Data", timeout=120000)
    assert other.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")
    assert not errors, errors


def main():
    tmp = Path(tempfile.mkdtemp(prefix="flow_library_"))
    held = os.environ.get("MZLAB_PIPE_SITE")
    port = lib.free_port()
    server = None
    try:
        site = Path(held) if held else built(tmp)
        server = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(port), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        url = f"http://127.0.0.1:{port}/"
        for _ in range(100):
            try:
                urllib.request.urlopen(url, timeout=2)
                break
            except OSError:
                threading.Event().wait(0.2)
        with sync_playwright() as p:
            check(p.chromium.launch(), url, tmp)
        print("ok")
    finally:
        if server:
            server.terminate()
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
