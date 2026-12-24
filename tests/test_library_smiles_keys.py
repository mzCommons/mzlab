"""tools/library_smiles_keys.py: a GNPS record with only a SMILES gets its InChIKey at build time; what the source says is never changed. Invented records, no RDKit needed."""
import re
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import library_smiles_keys as sk  # noqa: E402
import librerie_extra as ex  # noqa: E402
import librerie_pacchetti as lp  # noqa: E402

MADE = "CCCCCCCCCCCCCC-DDDDDDDDDD-N"
OWN = "AAAAAAAAAAAAAA-BBBBBBBBBB-N"


class Stand:
    """Stands in for RDKit: `C...` is a structure, an InChI of version 1 is readable."""

    def from_smiles(self, s):
        return MADE if s.startswith("C") else ""

    def reads_inchi(self, s):
        return s.startswith("InChI=1S/")


def rec(*lines):
    return ["BEGIN IONS", "PEPMASS=100.5", *lines, "50.5 1", "END IONS"]


@pytest.mark.parametrize("lines,how", [
    (["SMILES=CCO"], "made"),
    (['SMILES="CCO"', "INCHI=N/A", "INCHIAUX=N/A"], "made"),
    (["INCHIKEY=N/A", "SMILES=CCO"], "made"),
    (["INCHI=" + OWN, "SMILES=CCO"], "made"),                   # not an InChI
    (["INCHIKEY=" + OWN, "SMILES=CCO"], "source"),
    (["INCHIAUX=" + OWN, "SMILES=CCO"], "source"),
    (["INCHIAUX=" + OWN[:14], "SMILES=CCO"], "source"),
    (['INCHI="InChI=1S/x"', "SMILES=CCO"], "source"),
    (["INCHI=1S/x", "SMILES=CCO"], "source"),
    (["SMILES=N/A"], "none"),
    (["SMILES=not a structure"], "none"),
    ([], "none"),
])
def test_only_a_record_without_a_usable_key_or_inchi_gets_one(lines, how):
    r = rec(*lines)
    out, got = sk.with_key(r, Stand())
    assert got == how
    if how == "made":
        assert ex.key_of(ex.fields(out)) == MADE and sum(s.upper().startswith("INCHIKEY=") for s in out) == 1
        assert [s for s in r if not s.startswith("INCHIKEY=")] == [s for s in out if not s.startswith("INCHIKEY=")]
    else:
        assert out == r


def test_the_copy_keeps_every_record_and_the_cache_is_not_touched(tmp_path):
    src, said = tmp_path / "gnps-pos.mgf", []
    src.write_text("".join("\n".join(r) + "\n\n" for r in (rec("SMILES=CCO", "NAME=5\u00b2"), rec("INCHIKEY=" + OWN), rec())), encoding="utf-8", newline="\n")      # the library files have LF, on Windows too
    before = src.read_bytes()
    (tmp_path / "w").mkdir()
    out = sk.complete(src, tmp_path / "w" / src.name, Stand(), said.append)
    assert src.read_bytes() == before
    assert out.read_text(encoding="utf-8").replace(f"INCHIKEY={MADE}\n", "") == before.decode()
    assert said == ["gnps-pos: 3 records: 1 with a key or an InChI, 1 keys calculated from the SMILES, 1 without a usable structure"]


def test_without_rdkit_the_records_stay_as_they_are_and_the_build_says_so(tmp_path, monkeypatch):
    monkeypatch.setitem(sys.modules, "rdkit", None)
    assert sk.maker() is None
    said = []
    assert sk.complete(tmp_path / "gnps-pos.mgf", tmp_path / "x.mgf", None, said.append) == tmp_path / "gnps-pos.mgf"
    assert said[0].startswith("::warning::gnps-pos.mgf: RDKit is not installed")


def test_the_real_rdkit_gives_the_known_keys():
    pytest.importorskip("rdkit")
    m = sk.Maker()                                               # checks KNOWN itself
    assert m.from_smiles("C1CC") == "" and m.from_smiles("") == "" and m.from_smiles("*") == ""
    assert m.reads_inchi("InChI=1S/CH4/h1H4") and not m.reads_inchi("InChI=" + OWN)


def test_the_workflows_install_rdkit_before_the_build_and_renew_the_cache():
    for name, keys in (("pages.yml", 1), ("release.yml", 2)):
        text = (ROOT / ".github" / "workflows" / name).read_text(encoding="utf-8")
        assert len(re.findall(r"'tools/librerie_pacchetti\.py'.*'tools/library_smiles_keys\.py', 'tools/requirements-libraries\.txt'", text)) == keys
        assert text.index("-r tools/requirements-libraries.txt") < text.index("python tools/librerie_pacchetti.py --out")


@pytest.mark.parametrize("make", [None, Stand()])
def test_only_the_gnps_input_gets_keys_and_its_attribution_says_so(tmp_path, make):
    work = tmp_path / "w"
    work.mkdir()
    pk = {f"{k}-pos": {"file": f"{k}-pos.mgf", "records": 1} for k in ("msnlib", "gnps")}
    for p in pk.values():
        (tmp_path / p["file"]).write_text("\n".join(rec("SMILES=CCO")) + "\n\n", encoding="utf-8")
    inputs, parts = [], []
    lp.add_extra("pos", tmp_path, pk, work, make, inputs, parts)
    assert inputs == [(tmp_path / "msnlib-pos.mgf", None), ((work if make else tmp_path) / "gnps-pos.mgf", lp.GNPS_TOP_PEAKS)]
    assert [sk.NOTE in q["attribution"] for q in parts] == [False, bool(make)]
    assert (MADE in inputs[1][0].read_text(encoding="utf-8")) == bool(make)
