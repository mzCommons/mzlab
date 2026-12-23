#!/usr/bin/env python3
"""The list of the file versions and instrument models a real file has verified: `crates/mzlab-core/data/known-formats.json`.

The register is `libreria/compatibilita/versioni.csv` and `modelli.csv` of the private repository. Only the format, the mark, its value, its state and the model
name come out: never the column that says which file proved it. `write` makes the list again, `check` fails when it is not what the register gives.
  python3 tools/known_formats.py write|check"""
import csv
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from dati_percorsi import radice  # noqa: E402

OUT = ROOT / "crates" / "mzlab-core" / "data" / "known-formats.json"
REGISTER = "libreria/compatibilita"
MARKS = {
    "versione": "version",
    "tipo in MSScan.xsd": "type in MSScan.xsd",
    "inizio del file": "start of the file",
    "compressione": "compression",
    "schema": "schema",
    "tabella dei parametri": "parameter table",
    "blocco di scansione": "scan block version",
    "versione del file": "file version",
    "versione di _HEADER.TXT": "_HEADER.TXT version",
    "byte per punto": "bytes per point",
}
# known: a real file verified it; nearest: read with the closest layout, no file seen; unseen: no file seen and no layout to try
STATES = {"provata": "known", "vicina": "nearest", "mai_vista": "unseen"}


def rows(path: Path) -> list[dict]:
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter=";"))


def build(versions: list[dict], models: list[dict]) -> dict:
    """The public list. A mark or a state this tool has no English word for stops it: nothing of the register goes out unread."""
    out: dict[str, dict] = {}
    entry = lambda i: out.setdefault(i, {"id": i, "marks": [], "models": []})  # noqa: E731
    for r in versions:
        above = re.fullmatch(r"(\d+) e oltre", r["valore"])
        mark = {"mark": MARKS[r["segno"]], "value": above[1] if above else r["valore"], "state": STATES[r["stato"]]}
        entry(r["formato"])["marks"].append(mark | ({"and_above": True} if above else {}))
    for r in models:
        entry(r["formato"])["models"].append(r["modello"])
    for e in out.values():
        e["models"] = sorted(set(e["models"]))
    return {"schema": "known-formats/1", "formats": [out[k] for k in sorted(out)]}


def text(doc: dict) -> str:
    """One format a block, one mark a line: a new version is one line of the diff."""
    j = lambda x: json.dumps(x, ensure_ascii=False)  # noqa: E731
    blocks = []
    for e in doc["formats"]:
        marks = ",\n".join("   " + j(m) for m in e["marks"])
        models = ",\n".join("   " + j(m) for m in e["models"])
        blocks.append(f' {{"id": {j(e["id"])},\n  "marks": [' + (f"\n{marks}\n  " if marks else "") + '],\n  "models": [' + (f"\n{models}\n  " if models else "") + "]}")
    return f'{{"schema": {j(doc["schema"])}, "formats": [\n' + ",\n".join(blocks) + "\n]}\n"


def main(argv: list[str]) -> int:
    if argv not in (["write"], ["check"]):
        print(__doc__, file=sys.stderr)
        return 2
    base = radice()
    if not base or not (base / REGISTER / "versioni.csv").exists():
        print("known_formats: the private register is not here (MZLAB_DATI)", file=sys.stderr)
        return 3
    new = text(build(rows(base / REGISTER / "versioni.csv"), rows(base / REGISTER / "modelli.csv")))
    if argv == ["write"]:
        OUT.write_text(new, encoding="utf-8")
        print(OUT.relative_to(ROOT))
        return 0
    if not OUT.exists() or OUT.read_text(encoding="utf-8") != new:
        print("known_formats: the list is not what the register gives: run `python3 tools/known_formats.py write`", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
