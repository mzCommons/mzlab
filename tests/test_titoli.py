"""Panel titles (mzlab/web/titoli.js): one naming scheme, every panel type x signal, English."""
import json
import os
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"
ENV = {**os.environ, "NODE_OPTIONS": ""}  # the page catalogs are loaded by the script itself
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

JS = """
globalThis.window = globalThis;
const fs = require("fs"), path = require("path");
const lang = process.argv[1];
globalThis.I18N_LANG = lang;
require(%(web)r + "/i18n.js");
for (const f of fs.readdirSync(path.join(%(web)r, "lang", lang)).sort()) new Function("I18N", fs.readFileSync(path.join(%(web)r, "lang", lang, f), "utf8"))(globalThis.I18N);
globalThis.ESP = new Function(fs.readFileSync(%(web)r + "/esperimenti.js", "utf8") + "\\nreturn ESP;")();  // the page loads esperimenti.js before titoli.js
globalThis.AZIONI = { register() {} };
new Function(fs.readFileSync(%(web)r + "/sim-ui.js", "utf8"))();  // the ion names of the SIM panels (the page loads sim-ui.js too)
require(%(titoli)r);
const cases = JSON.parse(process.argv[2]);
console.log(JSON.stringify(cases.map(([p, ctx]) => TITOLI.nome(p, ctx))));
"""

CASES = {
    "ms2_single_chrom": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": 414.1, "title": "@ms2tic"}, {"nPrec": 1}),
    "ms2_several_all": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": None, "title": "@ms2tic"}, {"nPrec": 3}),
    "ms2_several_one": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": 414.1, "title": "@ms2prec:414.1"}, {"nPrec": 3}),
    "ms2_spec": ({"type": "spec", "tab": "ms2", "level": 2, "prec": 414.1, "title": "@product:414.1"}, {}),
    "ms1_chrom": ({"type": "chrom", "tab": "full", "kind": "tic", "title": "@chrom"}, {}),
    "ms1_spec": ({"type": "spec", "tab": "full", "level": 1, "title": "@spec"}, {}),
    "linked_survey": ({"type": "spec", "level": 1, "duo": 3, "title": "@spec"}, {}),
    "linked_empty": ({"type": "spec", "level": 2, "dda": 2, "title": "MS2"}, {}),
    "linked_product": ({"type": "spec", "level": 2, "dda": 2, "title": "MS2 of 301.1200"}, {}),
    "linked_custom": ({"type": "spec", "level": 2, "dda": 2, "title": "Control 1"}, {}),
    "tic_and_bpc": ({"type": "chrom", "tab": "full", "kind": "tic", "channels": ["tic", "bpc"], "title": "@chrom"}, {}),
    "bpc_without_tic": ({"type": "chrom", "tab": "full", "kind": "tic", "channels": ["bpc", "ms|1||||EMS|+"], "title": "@chrom"}, {}),
    "mrm_all": ({"type": "mrm", "tab": "mrm", "tr": "", "title": "@mrm"}, {}),
    "mrm_one": ({"type": "mrm", "tab": "mrm", "tr": ["414.1>195.0"], "title": "@mrm"}, {}),
    "pda_all": ({"type": "chrom", "kind": "pda", "mz0": None, "title": "@chrom"}, {}),
    "pda_one": ({"type": "chrom", "kind": "pda", "mz0": 254, "mz1": 254, "title": "@chrom"}, {}),
    "pda_range": ({"type": "chrom", "kind": "pda", "mz0": 250, "mz1": 260, "title": "@chrom"}, {}),
    "uv": ({"type": "spec", "uv": True, "level": 1, "title": "@uv"}, {}),
    "typed": ({"type": "chrom", "kind": "tic", "title": "My trace"}, {}),
    "sim_no_q1": ({"type": "mrm", "tab": "mrm", "tr": ["i0"], "title": "@sim"}, {}),
    "sim_q1": ({"type": "mrm", "tab": "mrm", "tr": ["305.1"], "title": "@sim"}, {}),
    "ms3_single_chrom": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": 194.1, "title": "@ms2tic"}, {"nPrec": 1, "lv": 3}),
    "ms3_several_all": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": None, "title": "@ms2tic"}, {"nPrec": 2, "lv": 3}),
    "ms3_several_one": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": 194.1, "title": "@ms2prec:194.1"}, {"nPrec": 2, "lv": 3}),
    "ms3_spec": ({"type": "spec", "tab": "ms2", "level": 3, "prec": 194.1, "title": "@product:194.1"}, {}),
    "ms5_chrom": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": None, "title": "@ms2tic"}, {"nPrec": 2, "lv": 5}),
    "ms4_spec": ({"type": "spec", "tab": "ms2", "level": 4, "prec": None, "title": "@spec"}, {}),
    "precursor_scan_chrom": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": 150, "title": "@ms2prec:150"}, {"nPrec": 2, "fixed": True}),
    "precursor_scan_spec": ({"type": "spec", "tab": "ms2", "level": 2, "prec": 150, "title": "@product:150"}, {"fixed": True}),
    "neutral_loss_chrom": ({"type": "chrom", "tab": "ms2", "kind": "tic", "prec": None, "title": "@ms2tic"}, {"nPrec": 0}),
}
EXPECT = {
    "en": ["TIC · MS²", "TIC · MS² (all precursors)", "TIC · MS² · precursor 414.1", "MS² of 414.1", "TIC", "Spectrum", "MS¹", "MS²", "MS² of 301.1200", "Control 1", "TIC", "Base Peak", "MRM", "MRM · 414.1>195.0",
           "DAD TWC", "XWC 254 nm", "XWC 250–260 nm", "UV spectrum", "My trace", "SIM · ion 1", "SIM · 305.1",
           "TIC · MS³", "TIC · MS³ (all precursors)", "TIC · MS³ · precursor 194.1", "MS³ of 194.1",
           "TIC · MS⁵ (all precursors)", "MS⁴",
           "TIC · precursors of 150", "Precursors of 150", "TIC · MS²"],
}


def test_titles():
    lang = "en"
    code = JS % {"web": str(WEB), "titoli": str(WEB / "titoli.js")}
    out = subprocess.run(["node", "-e", code, lang, json.dumps(list(CASES.values()))], check=True, capture_output=True, encoding="utf-8", env=ENV).stdout
    assert json.loads(out) == EXPECT[lang]


def test_chrom_and_spectrum_of_one_experiment_differ():
    code = JS % {"web": str(WEB), "titoli": str(WEB / "titoli.js")}
    cs = [CASES["ms2_single_chrom"], CASES["ms2_spec"]]
    top, spec = json.loads(subprocess.run(["node", "-e", code, "en", json.dumps(cs)], check=True, capture_output=True, encoding="utf-8", env=ENV).stdout)
    assert top != spec and "414.1" in spec and "414.1" not in top
