"""`flow_import` of the import .wasm (through Node) gives the run folder and the loss report of `mzlab-cli flow import`: every member of the package the CLI writes is the file of the
.wasm, byte for byte; only the `agent` of the record (the program that ran) differs. Synthetic tables of `tests/data/untargeted`.
Skipped without cargo, wasm-bindgen or node on a local machine; in CI it fails instead."""
import json
import struct
import zipfile
from pathlib import Path

import pytest
from cargo_util import cli, run, wasm_leg

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "tests" / "data" / "untargeted"
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
CASES = {
    "lipid_table": ([], "positive"),
    "lipids": (["mzmine/tabella_pos.csv"], "positive"),
    "msdial": (["msdial/allineamento.txt"], "negative"),
    "mzmine": (["mzmine/tabella_pos.csv", "mzmine/annotazioni_pos.csv"], "positive"),
    "gnps2": (["mzmine/fbmn_quant.csv", "mzmine/fbmn.mgf", "mzmine/fbmn_edges.csv", "gnps/biblioteca.tsv", "gnps/rete.tsv"], ""),
    "mztab": (["mztab/invented.mztab"], ""),
}


def unpack(b):
    out, p = {}, 0
    while p < len(b):
        n, d = struct.unpack_from("<HI", b, p)
        out[b[p + 6:p + 6 + n].decode()] = b[p + 6 + n:p + 6 + n + d]
        p += 6 + n + d
    return out


@pytest.mark.parametrize("case", CASES)
def test_the_browser_makes_the_files_of_the_cli(case, _import_pkg, tmp_path):
    names, polarity = CASES[case]
    files = [DATA / n for n in names]
    if case == "lipid_table":
        wide = tmp_path / "wide.csv"
        wide.write_text("id,mz,rt,datafile:A.mzML:area,lipid_annotations:lipid_annotations,lipid_annotations:ion_adduct,lipid_annotations:comment\n"
                        "1,500.1,1.0,10,PC 30:0,[M+H]+,MS1 only\n2,600.2,2.0,20,,,\n", encoding="utf-8")
        files.append(wide)
    if case == "lipids":
        panel = tmp_path / "panel.csv"
        panel.write_text("id,method,compound_name\n1,matchedlipid,PC O-34:1\n"
                         '1,matchedlipid,"PE 16:0/18:2(9Z,12Z)"\n2,matchedlipid,Cer d18:1/16:0\n'
                         "absent,matchedlipid,PC 34:1 | PE 34:1\n", encoding="utf-8")
        files.append(panel)
    body = tmp_path / "body"
    body.write_bytes(b"".join(struct.pack("<HI", len(f.name), f.stat().st_size) + f.name.encode() + f.read_bytes() for f in files))

    def wasm(op):
        run("node", str(ROOT / "tests" / "flow_import_node.js"), str(_import_pkg), op, polarity, str(body), str(tmp_path / op))
        return (tmp_path / op).read_bytes()
    pkg = tmp_path / "t.flowpkg"
    report = cli("flow", "import", *map(str, files), "--out", str(pkg), "--json", *(["--polarity", polarity] if polarity else [])).stdout
    assert json.loads(wasm("report")) == json.loads(report)
    folder = unpack(wasm("folder"))
    with zipfile.ZipFile(pkg) as z:
        ours = {n.rsplit("/", 1)[-1]: z.read(n) for n in z.namelist() if n != "manifest.json" and not n.startswith("attrib/")}
    folder.pop("import.identities.json", None)      # goes into the attribution table of the package
    record, native = json.loads(folder.pop("prov.json")), json.loads(ours.pop("prov.json"))
    assert (record.pop("agent")["platform"], native.pop("agent")["platform"]) == ("wasm", "native")
    assert record == native
    assert folder == ours
    if case == "lipid_table":
        only, = json.loads(folder["import.json"])["table"]["lipidAnnotations"]
        assert (only["name"], only["comment"], only["featureIndex"]) == ("PC 30:0", "MS1 only", 0)
    if case == "mzmine":
        table = json.loads(folder["import.json"])["table"]
        evidence, = table["lipidAnnotations"]
        assert table["features"][evidence["featureIndex"]]["id"] == evidence["id"] == "5"
        assert evidence["score"] == "0.97" and evidence["row"] == 5
        assert table["stats"]["lipidRowsDropped"] == 0
    if case == "lipids":
        rows = json.loads(folder["import.json"])["table"]["lipidAnnotations"]
        assert [r["structureLevel"] for r in rows] == ["species", "sn", "molecular", "ambiguous"]
        assert [r["shorthand"] for r in rows] == ["PC O-34:1", "PE 16:0/18:2(9Z,12Z)", "Cer 18:1;O2/16:0", None]
        assert rows[1]["bondPositions"] == ["", "9Z,12Z"]
        assert rows[2]["chainOrder"] == "roles"
        assert rows[3]["featureIndex"] is None
        # The amounts by class: the same text from the browser and the CLI.
        standards = tmp_path / "standards.csv"
        standards.write_text("id,class,conc,unit\n3,Cer,10,nM\n", encoding="utf-8")
        name = b"lipids/standards.csv"
        body.write_bytes(body.read_bytes() + struct.pack("<HI", len(name), standards.stat().st_size) + name + standards.read_bytes())
        ask = ["quant", "lipids", *map(str, files), "--standards", str(standards), "--polarity", polarity]
        assert wasm("lipids.csv").decode() == cli(*ask).stdout
        ours, native = json.loads(wasm("lipids")), json.loads(cli(*ask, "--json").stdout)
        assert native.pop("citation")
        assert ours == native
        assert [(c["class"], c["result"], c["unit"]) for c in ours["classes"]] == [("Cer", "absolute", "nM")]
        assert "competing_classes" in [e["reason"] for e in ours["excluded"]]
