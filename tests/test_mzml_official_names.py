"""An official example written with term names that changed later (`tests/data/mzml_official/manifest.json`, `MzMLFile_PDA.xml`) converts:
the mzML has the names of today, so mzLab's own check accepts it."""
import subprocess

from cargo_util import cli_bin
from test_mzml_official_wasm import FILES, fetch


def test_an_example_with_old_term_names_converts(tmp_path):
    src = fetch(FILES["MzMLFile_PDA.xml"])
    p = subprocess.run([str(cli_bin()), "file", "convert", str(src), "--out", str(tmp_path), "--json"], capture_output=True, encoding="utf-8")
    assert p.returncode == 0, p.stdout + p.stderr
    text = next(tmp_path.glob("*.mzML")).read_text(encoding="utf-8")
    assert 'name="Bruker U2 format"' in text and 'name="Bruker U2 file"' not in text
