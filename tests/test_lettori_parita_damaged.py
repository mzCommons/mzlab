"""Parity of a damaged mzPeak archive and of a `.wiff` whose `.wiff.scan` is lost, between the site and the app: the same tools, builds and skips as test_lettori_parita.py, in a file of its own for the size limit."""
import shutil
import subprocess
import sys
import zipfile

from test_lettori_parita import ROOT, da_cli, da_wasm, first_diff, sha, tools  # noqa: F401  (`tools` is the module fixture)


def test_a_damaged_mzpeak_is_a_partial_read_in_the_module_and_the_cli(tools):
    """MZPEAK-DAMAGED: one byte of a member changed, so its CRC-32 no longer matches. Both faces write the same mzML, name the cause in it, and the CLI exits 3."""
    src = ROOT / "crates/mzlab-lettori/tests/data/mzpeak/synth_chunked.mzpeak"
    ds = tools["tmp"] / "damaged.mzpeak"
    raw = bytearray(src.read_bytes())
    with zipfile.ZipFile(src) as z:
        m = z.getinfo("spectra_metadata.parquet")
    # past the local header (30 bytes and the name): a value of the first column pages
    raw[m.header_offset + 30 + len(m.filename) + 40] ^= 0x01
    ds.write_bytes(bytes(raw))
    cli = da_cli(tools, "mzpeak_damaged", ds, code=3)
    wasm = da_wasm(tools, "mzpeak", ds)
    assert b"warn.file.checksum" in cli and b"spectra_metadata.parquet" in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))


def test_a_wiff_without_its_scan_file_is_a_partial_read_in_the_module_and_the_cli(tools):
    """WIFF-ALONE: the total trace of the index, no spectrum, the cause in the mzML; the CLI exits 3."""
    out = tools["tmp"] / "alone"
    subprocess.run([sys.executable, str(ROOT / "tools/wiff_riferimento.py"), str(out / "pairs")], check=True, capture_output=True)
    ds = out / "one.wiff"
    shutil.copy(out / "pairs" / "one.wiff", ds)
    cli = da_cli(tools, "wiff_alone", ds, code=3)
    wasm = da_wasm(tools, "sciex", ds)
    assert b"warn.file.memberMissing" in cli and b'id="TIC"' in cli and b"<spectrum " not in cli
    assert sha(wasm) == sha(cli), (len(wasm), len(cli), first_diff(wasm, cli))
