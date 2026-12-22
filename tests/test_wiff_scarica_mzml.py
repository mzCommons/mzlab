"""«Download .mzML» of a .wiff sample on the site (rust-nativo.js `toMzml`: `to_mzml_with` of the `sciex` module, no optical matrix) is byte for byte the file of
`mzlab-cli file convert` with the same `--compression` (conv.dad false), for a Full Scan, a product-ion, a dense MRM pair and one with a DAD (the engine alone leaves out what `estesi` writes: SRM dwell and
energy, isolation offsets, the TIC and BPC of a Full Scan). Synthetic pairs of tools/wiff_riferimento.py only. Skipped without cargo, wasm-bindgen or node."""
import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, run, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


@pytest.fixture(scope="module")
def work(tmp_path_factory):
    d = tmp_path_factory.mktemp("scarica")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(d / "mod"), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", "sciex-cold")))
    build("-p", "mzlab-cli")
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_riferimento.py"), str(d / "ref")], check=True, capture_output=True)
    subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_mixed_pi.py"), str(d / "ref")], check=True, capture_output=True)
    return d


@pytest.mark.parametrize(("stem", "comp"), [("one", "standard"), ("totale", "standard"), ("prodotto", "standard"), ("transizioni", "standard"), ("transizioni", "smallest")])
def test_the_download_is_the_file_of_the_cli(work, stem, comp):
    pair = [work / "ref" / f"{stem}.wiff", work / "ref" / f"{stem}.wiff.scan"]
    site, out = work / f"{stem}.{comp}.mzML", work / f"{stem}.{comp}"
    run("node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(site), "0", comp, *map(str, pair))
    run(str(cli_bin()), "file", "convert", str(pair[0]), "--out", str(out), "--fresh", "--workers", "1", "--compression", comp)
    cli = sorted(out.glob("*.mzML"))      # NAME.mzML, or NAME-ID.mzML per sample of a pair with several: sample 0 is the first
    assert cli and site.read_bytes() == cli[0].read_bytes(), cli


@pytest.mark.parametrize("stem", ["one", "totale", "prodotto"])
def test_sparse_counts_download_as_centroids_on_the_site_and_in_the_cli(work, stem):
    """The `.wiff` reader calls every scan profile, but these synthetic samples hold isolated counts: the site's `.wasm` route and the CLI both write them as centroids
    (MS:1000127, never the profile term), say so in the run, and are the same bytes (`--spectrum auto`, the default of both)."""
    pair = [work / "ref" / f"{stem}.wiff", work / "ref" / f"{stem}.wiff.scan"]
    site, out = work / f"{stem}.auto.mzML", work / f"{stem}.auto"
    run("node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(site), "0", "standard", *map(str, pair))
    run(str(cli_bin()), "file", "convert", str(pair[0]), "--out", str(out), "--fresh", "--workers", "1")
    cli = sorted(out.glob("*.mzML"))[0].read_bytes()
    assert site.read_bytes() == cli
    assert b"MS:1000127" in cli and b"MS:1000128" not in cli and b"mzLab spectrum type" in cli


@pytest.mark.parametrize("comp", ["standard", "smallest", "none"])
def test_a_sample_of_the_readers_module_downloads_as_the_cli_writes_it(work, comp):
    """The second sample of `mistopi` only the readers module reads (converted at the loading, shell.js `moduloToMzml`): «Download .mzML» writes it again with
    `to_mzml_with` without the optical matrix (conversione.js `again`), the file of `mzlab-cli file convert` with the same compression (conv.dad false)."""
    pair = [work / "ref" / "mistopi.wiff", work / "ref" / "mistopi.wiff.scan"]
    site, out = work / f"mistopi.{comp}.mzML", work / f"mistopi.{comp}"
    run("node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(site), "1", comp, *map(str, pair))
    run(str(cli_bin()), "file", "convert", str(pair[0]), "--out", str(out), "--fresh", "--workers", "1", "--compression", comp)
    cli = sorted(out.glob("*.mzML"))
    assert len(cli) == 2 and site.read_bytes() == cli[1].read_bytes(), cli


@pytest.mark.parametrize("comp", ["standard", "smallest"])
def test_a_sample_with_an_optical_detector_downloads_without_its_matrix(work, comp):
    """`dadmetodo` has a DAD: the file of the loading (the UV panel reads it) carries the optical matrix, «Download .mzML» does not: it is the file of
    `mzlab-cli file convert` with the same compression and conv.dad false, also in "standard" where the file of the loading is already written."""
    pair = [work / "ref" / "dadmetodo.wiff", work / "ref" / "dadmetodo.wiff.scan"]
    site, load, out = work / f"dad.{comp}.mzML", work / "dad.load.mzML", work / f"dad.{comp}"
    run("node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(site), "0", comp, *map(str, pair))
    subprocess.run(["node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(load), "0", "standard", *map(str, pair)], check=True, env={**os.environ, "MZLAB_DAD": "1"})
    run(str(cli_bin()), "file", "convert", str(pair[0]), "--out", str(out), "--fresh", "--workers", "1", "--compression", comp)
    cli = sorted(out.glob("*.mzML"))
    assert cli and site.read_bytes() == cli[0].read_bytes(), cli
    uv = b'accession="MS:1000804"'      # electromagnetic radiation spectrum: one per instant of the detector
    assert uv in load.read_bytes() and uv not in site.read_bytes(), "the case must have a detector the download leaves out"


@pytest.mark.parametrize("stem", ["prodotto", "ida", "totale", "epi3200", "ms3"])
def test_the_centroid_copy_is_the_file_of_the_flow_step(work, stem):
    """The mzML the Flow page makes of a .wiff for `spectra.ms2` (rust-nativo.js `toMzml` with `centroid`) is the file `spectra.centroid` of `mzlab-cli flow run` writes: the engine alone leaves out the
    isolated m/z and window of the scan, so a SWATH window would lose its precursor."""
    pair = [work / "ref" / f"{stem}.wiff", work / "ref" / f"{stem}.wiff.scan"]
    site, plan, out = work / f"{stem}.cen.mzML", work / f"{stem}.plan.json", work / f"{stem}.cen"
    subprocess.run(["node", str(ROOT / "tests" / "mzml_scarica_node.js"), str(work / "mod"), str(site), "0", "standard", *map(str, pair)], check=True, env={**os.environ, "MZLAB_CENTROID": "1"})
    plan.write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": pair[0].name, "type": "raw"}], "steps": [{"id": "cen", "step": "spectra.centroid@1", "in": {"source": [f"file:{pair[0].name}"]}}]}), encoding="utf-8")
    run(str(cli_bin()), "flow", "run", str(plan), "--in", str(work / "ref"), "--out", str(out))
    cli = sorted(out.glob("*.mzML"))
    assert len(cli) == 1 and site.read_bytes() == cli[0].read_bytes(), cli
    assert b"MS:1000035" in site.read_bytes(), "the case must have profile scans"
