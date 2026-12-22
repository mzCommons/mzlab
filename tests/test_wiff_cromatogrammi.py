"""The chromatograms of a .wiff sample on the site equal those of `mzlab-cli file convert`, byte for byte (synthetic pairs of tools/wiff_cromatogrammi.py: Full Scan
and MRM experiments in one sample, two MRM experiments, Full Scan alone): one `TIC` and one `BPC` for the sample (a point for every index row of all
its experiments), then the SRM chromatograms. The engine (mzlab-wasm, `native_to_mzml`)
against the CLI, with the same compression; their data arrays (time, intensity) byte for byte. The readers module (`sciex`) against the CLI, whole mzML:
the enhanced product-ion, precursor-ion and neutral-loss experiments with a TIC and a BPC, MS3 with a TIC only (`variante` of tools/wiff_riferimento.py, tools/wiff_modes.py).
Skipped without cargo, wasm-bindgen or node."""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, run, wasm_leg, wasm_module, with_sciex

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
WASM = ROOT / "target/wasm32-unknown-unknown/release"
PAIRS = ("fsmrm", "duemrm", "solofs")
CHROM = re.compile(rb"<chromatogram [^>]*>.*?</chromatogram>", re.S)


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("cromatogrammi")
    build("--target", "wasm32-unknown-unknown", "-p", "mzlab-wasm")
    build("-p", "mzlab-cli")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "eng"), str(WASM / "mzlab_wasm.wasm"))
    with_sciex(d)   # the engine has no .wiff reader: the `sciex` module opens the pair
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_cromatogrammi.py"), str(d / "in")], check=True, capture_output=True)
    for n in PAIRS:
        # the scan experiment of `fsmrm` has no mass table: the method is read no further, the transitions after it have no masses and the conversion is a partial one (exit 3) that says it
        cli = subprocess.run([str(cli_bin()), "file", "convert", str(d / "in" / f"{n}.wiff"), "--out", str(d / "cli")], cwd=ROOT, capture_output=True, encoding="utf-8")
        assert (cli.returncode, "warn.wiff.noMasses" in cli.stderr) == ((3, True) if n == "fsmrm" else (0, False)), cli.stderr
        run("node", str(ROOT / "tests" / "mzml_nativo_node.js"), str(d / "eng"), str(d / f"{n}.mzML"), "0", str(d / "in" / f"{n}.wiff"), str(d / "in" / f"{n}.wiff.scan"))
    return d


def chroms(p: Path):
    return CHROM.findall(p.read_bytes())


def arrays(c):
    """The id, length and data arrays of a chromatogram (the engine leaves out the SRM dwell and energy parameters that `estesi` writes, rust-nativo.js `writerOf`)."""
    return re.search(rb' id="[^"]*" defaultArrayLength="\d+"', c).group(0), re.search(rb"<binaryDataArrayList.*</binaryDataArrayList>", c, re.S).group(0)


def ids(cs):
    return [re.search(rb' id="([^"]*)"', c).group(1).decode() for c in cs]


@pytest.mark.parametrize("name", PAIRS)
def test_the_engine_lists_the_chromatograms_of_convert(work, name):
    want = json.loads((work / "in" / "attesi.json").read_text())[name]
    got = ids(chroms(work / f"{name}.mzML"))
    assert ["SRM" if g.startswith("SRM ") else g for g in got] == want, got


@pytest.mark.parametrize("name", PAIRS)
def test_the_chromatograms_are_those_of_convert_byte_for_byte(work, name):
    eng, cli = chroms(work / f"{name}.mzML"), chroms(work / "cli" / f"{name}.mzML")
    assert ids(eng) == ids(cli)
    for e, c in zip(eng, cli):
        assert arrays(e) == arrays(c), (e[:600], c[:600])


MODULE = {"variante": ["TIC", "BPC"], "MS3": ["TIC"], "NL": ["TIC", "BPC"], "MRM": ["TIC", "BPC", "SRM", "SRM", "SRM"]}


@pytest.fixture(scope="module")
def module(tmp_path_factory):
    d = tmp_path_factory.mktemp("cromatogrammi_modulo")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "mod"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "sciex-cold")))
    build("-p", "mzlab-cli")
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(d / "in")], check=True, capture_output=True)
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_modes.py"), str(d)], check=True, capture_output=True)
    for p in (d / "modi").glob("*.wiff*"):
        shutil.copy(p, d / "in" / p.name)
    return d


@pytest.mark.parametrize("name", MODULE)
def test_the_module_writes_the_mzml_of_convert(module, name):
    pair = [module / "in" / f"{name}.wiff", module / "in" / f"{name}.wiff.scan"]
    plan = module / f"plan-{name}.json"
    plan.write_text(json.dumps({"members": [{"name": p.name, "path": str(p)} for p in pair], "out": str(module / f"mod-{name}.mzML")}))
    run("node", str(ROOT / "tests" / "lettori_parita_node.js"), str(module / "mod"), str(plan))
    run(str(cli_bin()), "file", "convert", str(pair[0]), "--out", str(module / f"cli-{name}"), "--fresh", "--workers", "1")
    mod, cli = (module / f"mod-{name}.mzML").read_bytes(), (module / f"cli-{name}" / f"{name}.mzML").read_bytes()
    assert mod == cli
    got = [g.split(" ")[0] for g in ids(chroms(module / f"mod-{name}.mzML"))]
    assert got == MODULE[name], got
