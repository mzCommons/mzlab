"""The m/z a spectrum of the page is searched («What is it?», libreria.js) with: the isolated ion of the scan (`ion`), when the file's precursor is another one. Invented values."""
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")


def node(code):
    return json.loads(subprocess.run(["node", "-e", code], capture_output=True, text=True, check=True).stdout)


ION = [("{ prec: 400.2, ion: 401.2 }", 401.2),               # the scan of the file: its precursor is a guess, `ion` is what was isolated
       ("{ prec: 400.2 }", 400.2),
       ("{ scan: { prec: 400.2, ion: 401.2 } }", 401.2),     # the scan record of a DDA panel, drawn (`_prec` is set)
       ("{ scan: { prec: 400.2 } }", 400.2)]


@pytest.mark.parametrize("fields,want", ION)
def test_a_spectrum_is_searched_with_its_isolated_ion(fields, want):
    panel = f"""{{ k: 0, sid: 9, _prec: 400.2, _a: {{ data: [{{ f: {{ file: "a.mzML", polarity: "positive" }}, d: {{ mz: [100], y: [5], ...{fields} }} }}] }} }}"""
    code = (WEB / "libreria.js").read_text(encoding="utf-8")
    query = re.search(r"^  function queryOf\(.*?^  }$", code, re.S | re.M).group(0)
    assert node(f"{query}; console.log(JSON.stringify(queryOf({panel}).prec));") == want
