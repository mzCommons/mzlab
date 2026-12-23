"""InChIKeys for the GNPS records that give their structure only as a SMILES (LIB-SMILES-KEY, #7389; tools/librerie_pacchetti.py calls this at build time).

mzLab groups the results by the first block of the InChIKey. Its own code makes a key from an InChI, not from a SMILES: that needs RDKit, which runs only here and is
never part of the program. A key or an InChI of the source always wins; the new line is `INCHIKEY=`, as the source itself would write it.
The RDKit version is the one pinned with hashes in tools/requirements-libraries.txt: the same input always gives the same package.
"""
from __future__ import annotations

import re
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import librerie_extra as extra

PINS = Path(__file__).with_name("requirements-libraries.txt")
RDKIT = re.search(r"^rdkit==([\d.]+)", PINS.read_text(encoding="utf-8"), re.M)[1]
NOTE = f" Where a record gives a structure only as SMILES, its InChIKey was calculated from it with RDKit {RDKIT}."
KEY = re.compile(r"[A-Z]{14}(-[A-Z]{10}-[A-Z])?")
# (SMILES, InChIKey) checked before use: a stereocentre, a salt, a charge
KNOWN = (("CCO", "LFQSCWFLJHTTHZ-UHFFFAOYSA-N"), ("C[C@H](N)C(=O)O", "QNAYBMKLOCPYGJ-REOHCLBHSA-N"),
         ("CC(=O)[O-].[Na+]", "VMHLLURERBWHNL-UHFFFAOYSA-M"), ("C[N+](C)(C)CCO", "OEYIOHPDSNJKLS-UHFFFAOYSA-N"))


class Maker:
    """Keys from SMILES and InChI with RDKit; the same structure is calculated once."""

    def __init__(self):
        import rdkit
        from rdkit import Chem, RDLogger
        if [int(x) for x in rdkit.__version__.split(".")] != [int(x) for x in RDKIT.split(".")]:      # RDKit says 2026.09.3, PyPI 2026.9.3
            raise SystemExit(f"RDKit {rdkit.__version__} is not the pinned {RDKIT} ({PINS.name}): build stopped")
        RDLogger.DisableLog("rdApp.*")
        self.chem, self.seen = Chem, {}
        bad = [s for s, want in KNOWN if self.from_smiles(s) != want]
        if bad:
            raise SystemExit(f"RDKit gives another InChIKey for {', '.join(bad)}: build stopped")

    def from_smiles(self, smiles: str) -> str:
        """The InChIKey, or "" when the text is not a structure."""
        if smiles not in self.seen:
            mol = self.chem.MolFromSmiles(smiles)
            key = self.chem.MolToInchiKey(mol) if mol is not None and mol.GetNumAtoms() else ""
            self.seen[smiles] = key if KEY.fullmatch(key or "") else ""
        return self.seen[smiles]

    def reads_inchi(self, inchi: str) -> bool:
        return KEY.fullmatch(self.chem.InchiToInchiKey(inchi) or "") is not None


def maker() -> Maker | None:
    """None where RDKit is not installed (a local build): the packages are then built without these keys."""
    try:
        return Maker()
    except ImportError:
        return None


def source_key(f: dict) -> bool:
    """The record names its key, also in `INCHIAUX` as GNPS and mzmine do (`parse/ident.rs` reads the same fields)."""
    return bool(extra.key_of(f)) or KEY.fullmatch(f.get("INCHIAUX", "").strip()) is not None


def with_key(rec: list[str], make: Maker) -> tuple[list[str], str]:
    """The record, with an `INCHIKEY` line when only its SMILES gives a key, and what was found: `source`, `made` or `none`."""
    f = extra.fields(rec)
    inchi = extra.clean_value(f.get("INCHI", "").strip('" '))
    if source_key(f) or (inchi and make.reads_inchi(inchi if inchi.startswith("InChI=") else "InChI=" + inchi)):
        return rec, "source"
    smiles = extra.smiles_of(f).strip('" ')
    key = make.from_smiles(smiles) if smiles else ""
    if not key:
        return rec, "none"
    body = [s for s in rec[1:-1] if s.partition("=")[0].strip().upper() not in extra.KEY_FIELDS]      # an empty or «N/A» key line would come first
    return [rec[0], f"INCHIKEY={key}", *body, rec[-1]], "made"


def complete(src: Path, dest: Path, make: Maker | None, say: Callable[[str], None] = print) -> Path:
    """Copies the filtered MGF `src` to `dest` with the missing keys and returns `dest`; without RDKit it returns `src` and says so."""
    if make is None:
        say(f"::warning::{src.name}: RDKit is not installed, so records with only a SMILES keep no InChIKey (pip install -r tools/requirements-libraries.txt)")
        return src
    n = Counter()
    with open(src, encoding="utf-8", newline="\n") as fh, open(dest, "w", encoding="utf-8", newline="\n") as out:
        for rec in extra.records(fh):
            rec, how = with_key(rec, make)
            n[how] += 1
            out.write("\n".join(rec) + "\n\n")
    say(f"{src.stem}: {sum(n.values())} records: {n['source']} with a key or an InChI, {n['made']} keys calculated from the SMILES, {n['none']} without a usable structure")
    return dest
