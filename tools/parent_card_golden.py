"""Writes tests/dati/parent_card.json: the `parent/1` card of a few synthetic structures, from the CLI (`mzlab-cli mol parent`), as the golden bytes that
the engine, the CLI, the app route and the molkit `.wasm` are all tested against; and tests/dati/parent_file.json: the card of structure files (an SDF
of two records, a UTF-16 molfile) read through `open/1`, as the file control of the Flow card reads them; and tests/dati/parent_kept.json: a stored
card of a structure file made again with new settings (request key `card`, `mol parent --card FILE`), as the Flow card does on an ion or time change.

    python3 tools/parent_card_golden.py            # needs target/debug/mzlab-cli (cargo build -p mzlab-cli)

Each case has the engine `request`, the `cli` arguments that make the same request (the reference MS2 file of a case is `ms2_bytes` written to
`ms2_name` by the test) and the expected `parent` text. Inputs are small generic molecules; no lab data.
"""
import base64
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target" / "debug" / "mzlab-cli"
MS2_NAME, MS2_BYTES = "ref_ms2.mzML", "stand-in for a reference MS2 file\n"
MS2_VENDOR = "ref_ms2.wiff"


def molfile(smiles: str) -> str:
    return subprocess.run([CLI, "mol", "draw", "smiles:" + smiles, "--format", "molfile"], capture_output=True, encoding="utf-8", check=True).stdout


CASES = [
    {"name": "phenol_chloro", "request": {"spec": "smiles:Oc1ccc(Cl)cc1"}, "cli": ["smiles:Oc1ccc(Cl)cc1"]},
    {"name": "tertiary_amine", "request": {"spec": "smiles:CCN(CC)CC"}, "cli": ["smiles:CCN(CC)CC"]},
    {"name": "carboxylic_acid_chloro", "request": {"spec": "smiles:O=C(O)c1ccccc1Cl"}, "cli": ["smiles:O=C(O)c1ccccc1Cl"]},
    {"name": "amino_acid", "request": {"spec": "smiles:NCC(=O)O"}, "cli": ["smiles:NCC(=O)O"]},
    {"name": "quaternary_ion", "request": {"spec": "smiles:C[N+](C)(C)C"}, "cli": ["smiles:C[N+](C)(C)C"]},
    {"name": "labelled_d3_13c", "request": {"spec": "smiles:[2H][13C]([2H])([2H])N"}, "cli": ["smiles:[2H][13C]([2H])([2H])N"]},
    {"name": "inchi_text", "request": {"spec": "InChI=1S/C6H5ClO/c7-5-1-3-6(8)4-2-5/h1-4,8H"}, "cli": ["InChI=1S/C6H5ClO/c7-5-1-3-6(8)4-2-5/h1-4,8H"]},
    {"name": "inchi_anion", "request": {"spec": "InChI=1S/C7H6O2/c8-7(9)6-4-2-1-3-5-6/h1-5H,(H,8,9)/p-1"}, "cli": ["InChI=1S/C7H6O2/c8-7(9)6-4-2-1-3-5-6/h1-5H,(H,8,9)/p-1"]},
    {"name": "molfile", "request": {"spec": "molfile:" + molfile("OC(=O)CCN")}, "cli": ["molfile:" + molfile("OC(=O)CCN")]},
    {
        "name": "adduct_rt_name_ms2",
        "request": {"spec": "smiles:OC(=O)c1ccccc1", "name": "parent P", "adduct": "[M-H]-", "rt": 6.5,
                    "ms2": {"file": MS2_NAME, "sha256": hashlib.sha256(MS2_BYTES.encode()).hexdigest(), "scan": 12}},
        "cli": ["smiles:OC(=O)c1ccccc1", "--set", "name=parent P", "--set", "adduct=[M-H]-", "--set", "rt=6.5", "--scan", "12"],
        "ms2_name": MS2_NAME, "ms2_bytes": MS2_BYTES,
    },
    {
        "name": "ms2_vendor_sample",
        "request": {"spec": "smiles:OC(=O)c1ccccc1",
                    "ms2": {"file": MS2_VENDOR, "sha256": hashlib.sha256(MS2_BYTES.encode()).hexdigest(), "scan": 2, "sample": 2}},
        "cli": ["smiles:OC(=O)c1ccccc1", "--scan", "2", "--sample", "2"],
        "ms2_name": MS2_VENDOR, "ms2_bytes": MS2_BYTES,
    },
]


def sdf_two() -> bytes:
    """Two records with a data item: the card is of the first and says so."""
    return (molfile("OC(=O)CCN") + ">  <ID>\nP1\n\n$$$$\n" + molfile("CCO") + "$$$$\n").encode("utf-8")


def utf16_titled() -> bytes:
    """A molfile with a title line, as UTF-16 with a byte-order mark: open/1 decodes it."""
    return ("parent P" + molfile("Oc1ccc(Cl)cc1")).encode("utf-16")


FILE_CASES = [("sdf_two_records", "two.sdf", sdf_two), ("utf16_molfile", "parent.mol", utf16_titled)]


def file_cases():
    out = []
    for name, file, make in FILE_CASES:
        data = make()
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / file).write_bytes(data)
            card = subprocess.run([str(CLI), "mol", "parent", str(Path(d) / file), "--json"], capture_output=True, encoding="utf-8", check=True).stdout
        out.append({"name": name, "file": file, "bytes_b64": base64.b64encode(data).decode("ascii"), "parent": card.rstrip("\n")})
    return out


# A molfile whose atom order is not the order of its SMILES (the acid O is atom 1 here, atom 2 in the SMILES): the pKa atom numbers stay those of the file.
REORDERED = ("\n  reordered\n\n  4  3  0  0  0  0  0  0  0  0999 V2000\n"
             + "".join(f"{x:10.4f}{y:10.4f}    0.0000 {e:<3} 0  0  0  0  0  0  0  0  0  0  0  0\n"
                       for x, y, e in ((0, 0, "C"), (1.5, 1, "O"), (1.5, 0, "C"), (2.5, -1, "O")))
             + "  1  3  1  0  0  0  0\n  3  2  1  0  0  0  0\n  3  4  2  0  0  0  0\nM  END\n")

# (case, stored card source, settings): the settings as engine keys; the CLI gives them with --set
KEPT = [
    ("sdf_records_ion_rt", "sdf_two_records", {"adduct": "[M-H]-", "rt": 4.2}),
    ("utf16_title_ion", "utf16_molfile", {"adduct": "[M+Na]+"}),
    ("reordered_atoms", "reordered", {"adduct": "[M-H]-"}),
    ("predictions_differ", "reordered_edited", {}),
]


def kept_cases(files):
    stored = {c["name"]: c["parent"] for c in files}
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "reordered.mol").write_text(REORDERED, encoding="utf-8")
        stored["reordered"] = subprocess.run([str(CLI), "mol", "parent", str(Path(d) / "reordered.mol"), "--json"], capture_output=True, encoding="utf-8", check=True).stdout.rstrip("\n")
    # a card edited by hand: its pKa group is not the one of its SMILES, so the new card lists the groups of the SMILES and says so
    edited = json.loads(stored["reordered"])
    edited["predicted"]["pka"]["groups"][0]["pka"] = 3.0
    stored["reordered_edited"] = json.dumps(edited, separators=(",", ":"), ensure_ascii=False)
    out = []
    for name, src, settings in KEPT:
        cli = [a for k, v in settings.items() for a in ("--set", f"{k}={v}")]
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "card.json").write_text(stored[src], encoding="utf-8")
            card = subprocess.run([str(CLI), "mol", "parent", "--card", str(Path(d) / "card.json"), *cli, "--json"], capture_output=True, encoding="utf-8", check=True).stdout
        out.append({"name": name, "card": stored[src], "settings": settings, "cli": cli, "parent": card.rstrip("\n")})
    return out


def main():
    for c in CASES:
        args = [str(CLI), "mol", "parent", *c["cli"], "--json"]
        with tempfile.TemporaryDirectory() as d:
            if "ms2_name" in c:
                (Path(d) / c["ms2_name"]).write_text(c["ms2_bytes"], encoding="utf-8")
                args += ["--ms2", str(Path(d) / c["ms2_name"])]
            c["parent"] = subprocess.run(args, capture_output=True, encoding="utf-8", check=True).stdout.rstrip("\n")
    out = ROOT / "tests" / "dati" / "parent_card.json"
    out.write_text(json.dumps({"cases": CASES}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(ROOT)}: {len(CASES)} cases")
    files = file_cases()
    out = ROOT / "tests" / "dati" / "parent_file.json"
    out.write_text(json.dumps({"cases": files}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(ROOT)}: {len(files)} cases")
    kept = kept_cases(files)
    out = ROOT / "tests" / "dati" / "parent_kept.json"
    out.write_text(json.dumps({"cases": kept}, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(ROOT)}: {len(kept)} cases")


if __name__ == "__main__":
    main()
