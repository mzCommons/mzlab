"""The module `valida` (crates/mzlab-lettori-wasm) writes through Node the archive of `mzlab-cli file mzpeak`, byte for byte, and the files of `file mgf` and `file mzml`: the example mzML, a profile and centroid file in the msconvert
style, and one with zstd arrays, which needs the decoder of the module `zstd` (without it the answer is the error the worker loads it for). Skipped without cargo, the wasm32 target,
wasm-bindgen or node."""
import subprocess
from pathlib import Path

import pytest
from cargo_util import build, cli_bin, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()


def run(*a):
    r = subprocess.run([str(x) for x in a], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return r.stdout


def module(out, family):
    built = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-lettori-wasm", "--no-default-features", "--features", family, runner=run)
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", out, built)
    return out / "mzlab_lettori_wasm.js"


def zstd_copy(text):
    """The arrays of an mzML, each stored in a zstd frame of raw blocks (no compressor is needed for that)."""
    import base64
    import re
    import zlib

    def frame(b):
        head = b"\x28\xb5\x2f\xfd\xa0" + len(b).to_bytes(4, "little")      # single segment, content size on 4 bytes, no checksum
        blocks = [b[i:i + 65536] for i in range(0, len(b), 65536)] or [b""]
        return head + b"".join(((len(x) << 3) | (i == len(blocks) - 1)).to_bytes(3, "little") + x for i, x in enumerate(blocks))

    def one(m):
        raw = zlib.decompress(base64.b64decode(m[1]))
        return "<binary>" + base64.b64encode(frame(raw)).decode() + "</binary>"
    out = re.sub(r"<binary>([^<]+)</binary>", one, text)
    out = re.sub(r'encodedLength="\d+"(.*?)<binary>([^<]*)<', lambda m: f'encodedLength="{len(m[2])}"{m[1]}<binary>{m[2]}<', out, flags=re.S)
    return re.sub(r'accession="MS:1000574" name="[^"]*"', 'accession="MS:1003780" name="zstd compression"', out)


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    pytest.importorskip("numpy")
    root = tmp_path_factory.mktemp("mzpeak")
    build("-p", "mzlab-cli", runner=run)
    files = root / "files"
    files.mkdir()
    (files / "example.mzML").write_bytes((ROOT / "mzlab/web/esempi/FullScan-10min.mzML").read_bytes())
    run("python3", "tools/mzml_msconvert_synthetic.py", files / "synthetic.mzML", "--scans", "30", "--peaks1", "200", "--peaks2", "40")
    (files / "zstd.mzML").write_text(zstd_copy((files / "synthetic.mzML").read_text(encoding="utf-8")), encoding="utf-8")
    return files, module(root / "valida", "valida"), module(root / "zstd", "zstd")


@pytest.mark.parametrize("name", ["example", "synthetic", "zstd"])
def test_same_bytes_as_the_command_line(built, tmp_path, name):
    files, valida, zstd = built
    src = files / f"{name}.mzML"
    run(cli_bin(), "file", "mzpeak", src, "--out", tmp_path / "cli")
    site = tmp_path / "site"
    site.mkdir()
    said = run("node", "tests/mzpeak_write_node.js", "--zstd", zstd, valida, site, src)
    want = (tmp_path / "cli" / f"{name}.mzpeak").read_bytes()
    assert f'"bytes":{len(want)}' in said
    assert (site / f"{name}.mzpeak").read_bytes() == want


@pytest.mark.parametrize("name", ["synthetic", "zstd"])
def test_the_same_mgf_as_the_command_line(built, tmp_path, name):
    files, valida, zstd = built
    src = files / f"{name}.mzML"
    run(cli_bin(), "file", "mgf", src, "--out", tmp_path / "cli")
    said = run("node", "tests/mzpeak_write_node.js", "--mgf", "--zstd", zstd, valida, tmp_path, src)
    want = (tmp_path / "cli" / f"{name}.mgf").read_bytes()
    assert want.startswith(b"BEGIN IONS\n") and f'"bytes":{len(want)}' in said
    assert (tmp_path / f"{name}.mgf").read_bytes() == want


@pytest.mark.parametrize("name", ["example", "synthetic", "zstd", "cut", "utf16"])
def test_the_same_mzml_as_the_command_line(built, tmp_path, name):
    files, valida, _ = built
    src = files / f"{name}.mzML"
    text = (files / "synthetic.mzML").read_text(encoding="utf-8")
    if name == "cut":
        src = tmp_path / "cut.mzML"
        src.write_text(text[:len(text) // 2], encoding="utf-8")
    elif name == "utf16":
        src = tmp_path / "utf16.mzML"
        src.write_bytes(text.replace("utf-8", "utf-16").replace("UTF-8", "UTF-16").encode("utf-16"))
    r = subprocess.run([str(cli_bin()), "file", "mzml", str(src), "--out", str(tmp_path / "cli")], cwd=ROOT, capture_output=True, encoding="utf-8")
    assert r.returncode == (3 if name == "cut" else 0), r.stderr
    site = tmp_path / "site"
    site.mkdir()
    # the arrays are copied: no decoder is needed for zstd
    said = run("node", "tests/mzpeak_write_node.js", "--mzml", valida, site, src)
    want = (tmp_path / "cli" / f"{name}.mzML").read_bytes()
    assert f'"bytes":{len(want)}' in said and ('"lost":0' in said) == (name != "cut")
    assert (site / f"{name}.mzML").read_bytes() == want


@pytest.mark.parametrize("flag,command,ext", [([], "mzpeak", "mzpeak"), (["--mgf"], "mgf", "mgf"), (["--mzml"], "mzml", "mzML")])
def test_several_files_saved_one_after_the_other_open_again(built, tmp_path, flag, command, ext):
    files, valida, zstd = built
    names = ["synthetic", "zstd"]
    site = tmp_path / "site"
    site.mkdir()
    run("node", "tests/mzpeak_write_node.js", *flag, "--zstd", zstd, valida, site, *[files / f"{n}.mzML" for n in names])
    for n in names:
        run(cli_bin(), "file", command, files / f"{n}.mzML", "--out", tmp_path / "cli")
        saved = site / f"{n}.{ext}"
        assert saved.read_bytes() == (tmp_path / "cli" / f"{n}.{ext}").read_bytes()
        run(cli_bin(), "file", "info", saved)


def test_without_the_decoder_the_worker_is_told(built, tmp_path):
    files, valida, _ = built
    assert '"error_key":"error.zstdModule"' in run("node", "tests/mzpeak_write_node.js", valida, tmp_path, files / "zstd.mzML")
