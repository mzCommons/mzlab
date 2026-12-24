#!/usr/bin/env python3
"""Reference tree: every public input that has an msconvert mzML beside it in the private data repository, compared.

    python3 tools/reader_coverage.py references [--cli PATH] [--work DIR] [--only TEXT]

The references sit in `dati/riferimenti_msconvert/formati`, a mirror of `dati/formati`: `<stem>.mzML` for a run of one
sample, `<stem>-<sample name>.mzML` for each sample of a SCIEX file (msconvert names the n-th sample of one name
`name (n)`), and for Thermo also `<stem>-centroid.mzML`, the vendor centroids. How they were written is in the LEGGIMI.md
of that folder. Each pair goes through `external_reference.run_dataset`; one JSON line per pair is kept in the work
folder, with the checks that differ and no value read from the data. Standard library only; a dev tool."""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import dati_percorsi  # noqa: E402
import external_reference as er  # noqa: E402

INPUTS, REFS = "dati/formati", "dati/riferimenti_msconvert/formati"
# The checks on what was measured; the others compare what the header of a spectrum or of a trace says about it.
DATA = ("count", "level", "rt", "points", "mz", "intensity", "chrom_count", "chrom_paired", "chrom_length", "chrom_intensity")
SRM_ONLY = "msconvert writes the scans of an SRM or SIM run as chromatograms only; here they are spectra too"


def _norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]", "", s.lower())


def sample_of(tail: str, names: list) -> int | None:
    """The 1-based sample whose reference ends in `tail`: msconvert writes `name`, then `name (2)`, `name (3)` for the
    samples that repeat a name; a file of one sample has no tail. The exact label wins; else the label with the
    characters a file name cannot hold removed, and only if one sample fits: two that collide are never guessed."""
    seen, labels = {}, []
    for nm in names:
        seen[nm] = seen.get(nm, 0) + 1
        labels.append(nm if seen[nm] == 1 else f"{nm} ({seen[nm]})")
    for same in (lambda x: x, _norm):
        hit = [i for i, lab in enumerate(labels, 1) if same(lab) == same(tail)]
        if len(hit) == 1:
            return hit[0]
        if hit:
            return None
    return 1 if len(names) == 1 and not tail else None


def sample_names(cli: Path, src: Path) -> list | None:
    p = subprocess.run([str(cli), "file", "info", str(src), "--json"], capture_output=True, text=True, timeout=600)
    try:
        return [s.get("name") or "" for s in json.loads(p.stdout)["files"][0]["samples"]]
    except (ValueError, KeyError, IndexError):
        return None


def jobs(cli: Path, base: Path, refs: Path) -> list:
    """One dataset of the harness per (input, sample) that has a reference; `skip` says why a pair cannot be compared."""
    out = []
    for src in sorted(p for p in base.rglob("*") if p.is_file() and p.suffix.lower() in (".wiff", ".raw")):
        folder = refs / src.parent.relative_to(base)
        rel = src.relative_to(base).as_posix()
        mine = sorted(p for p in folder.glob("*.mzML") if p.stem == src.stem or p.stem.startswith(src.stem + "-")) if folder.is_dir() else []
        if not mine:
            continue
        d = {"rel": rel, "input": f"{INPUTS}/{rel}", "peaks": "file", "compare": ["spectra", "arrays", "chromatograms"]}
        if src.suffix.lower() == ".raw":
            ref = folder / (src.stem + ".mzML")
            cen = folder / (src.stem + "-centroid.mzML")
            if ref.exists():
                more = {"reference_arrays": f"{REFS}/{cen.relative_to(refs).as_posix()}"} if cen.exists() else {}
                out.append({**d, "name": rel, "reference": f"{REFS}/{ref.relative_to(refs).as_posix()}", **more})
            continue
        names = sample_names(cli, src)
        taken = set()
        for k, ref in enumerate(mine, 1):
            one = {**d, "name": f"{rel} #{k}", "reference": f"{REFS}/{ref.relative_to(refs).as_posix()}", "nonzero_points": True}
            n = sample_of(ref.stem[len(src.stem):].lstrip("-"), names) if names is not None else None
            if names is None:
                one["skip"] = "refused"
            elif n is None:
                one["skip"] = "no sample of that name"
            elif n in taken:
                one["skip"] = "sample already compared"
            elif len(names) > 1:
                one["sample"] = str(n)
            if n is not None and "skip" not in one:
                taken.add(n)
            out.append(one)
    return out


def compare(d: dict, tol: dict, cli: Path) -> dict:
    """The harness result of one pair, reduced to the checks that differ. A run that msconvert writes as chromatograms
    only is compared again without the spectrum count; a file neither side finds an MS scan in is `empty`."""
    if "skip" in d:
        return {"rel": d["rel"], "name": d["name"], "status": d["skip"], "failed": []}
    r = er.run_dataset(d, tol, cli, None)
    failed = r.get("failed") or {}
    no_ms_spectra = "level" not in r["checked"]
    if "count" in failed and "conversion failed" in str(r["examples"].get("count")):
        ref = er.read_mzml(dati_percorsi.percorso(d["reference"]))
        empty = not any(s["level"] is not None for s in ref["spectra"]) and not any(c["ms"] for c in ref["chromatograms"])
        return {"rel": d["rel"], "name": d["name"], "status": "empty" if empty else "not converted", "failed": []}
    if "count" in failed and no_ms_spectra and r["checked"].get("chrom_paired"):
        r = er.run_dataset({**d, "ignore": {"count": SRM_ONLY, "paired": SRM_ONLY}}, tol, cli, None)
        failed = r.get("failed") or {}
    return {"rel": d["rel"], "name": d["name"], "status": "compared", "failed": sorted(failed),
            "checked": r["checked"], "bad": failed}


def run(work: Path, cli: Path, only: str | None) -> int:
    base, refs = dati_percorsi.percorso(INPUTS), dati_percorsi.percorso(REFS)
    if base is None or refs is None:
        print("SKIPPED: no data")
        return 0
    work.mkdir(parents=True, exist_ok=True)
    log = work / "reference_tree.jsonl"
    done = {json.loads(line)["name"] for line in log.read_text().splitlines()} if log.exists() else set()
    tol = json.loads(er.MANIFEST.read_text())["tolerances"]
    with log.open("a") as fh:
        for d in jobs(cli, base, refs):
            if d["name"] in done or (only and only not in d["name"]):
                continue
            rec = compare(d, tol, cli)
            fh.write(json.dumps(rec) + "\n")
            fh.flush()
            print(rec["status"], ",".join(rec["failed"]) or "-", rec["name"], file=sys.stderr, flush=True)
    return 0


def proof(recs: list) -> str:
    """The proof cell of one input from the results of its samples."""
    cmp = [r for r in recs if r["status"] == "compared"]
    if not cmp:
        both = any(r["status"] == "empty" for r in recs)
        return "reference (msconvert): no MS scan there either" if both else "none"
    n = f"{len(cmp)} sample{'s' if len(cmp) > 1 else ''}"
    data = sorted({c for r in cmp for c in r["failed"] if c in DATA})
    head = sorted({c for r in cmp for c in r["failed"] if c not in DATA})
    if data:
        k = sum(1 for r in cmp if set(r["failed"]) & set(DATA))
        return f"reference (msconvert), {n}: {k} differ in " + ", ".join(data + head)
    return f"reference (msconvert), {n}: " + ("data equal, headers differ in " + ", ".join(head) if head else "equal")
