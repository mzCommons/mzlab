"""Audit of the published GNPS/MSnLib library builds against their sources (issue #5524, LIB-LICENCE-AUDIT).

    python tools/library_build_audit.py --build                    # download the sources, filter them, audit the result (CI; needs the network)
    python tools/library_build_audit.py --cache DIR                # audit a folder written by tools/librerie_extra.py (provenance.json + MGF files)
    python tools/library_build_audit.py --cache DIR --catalog URL  # also read the published catalog (a file or an https URL, `librerie/catalogo.json`)

Three checks, each a problem (exit 1) when it fails:
- every kept record carries a licence line that the fail-closed rule of `librerie_extra.terms_ok` accepts for its package (repeated accessions are only noted: the builder merges them);
- the record counts and the source checksums of `provenance.json` match the MGF files on disk;
- every licence class in the catalog entries is one a package may hold (CC0, CC BY, CC BY-SA, dl-de/by-2-0, or the NIST open licence of DIMSpec).
The catalog contributor counts against the rebuilt counts are only listed: dedup and a newer source version change them without a licence problem.
The report goes to stdout and to `$GITHUB_STEP_SUMMARY`. No record is stored.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import urllib.request
from collections import Counter
from pathlib import Path

import librerie_dimspec as dimspec
import librerie_ei as libei
import librerie_extra as extra

FREE = ("CC0", "CC BY", "CC BY-SA", "dl-de/by-2-0")
ID_FIELDS = ("SPECTRUMID", "SPECTRUM_ID", "FEATURE_ID", "ACCESSION")


def accession(f: dict) -> str:
    return next((f[k] for k in ID_FIELDS if f.get(k)), "")


def audit_package(path: Path, licence: str) -> dict:
    """Counts of one filtered MGF: records, records with bad terms, records without a licence line, repeated and missing accessions."""
    out = {"records": 0, "bad_terms": 0, "no_licence": 0, "repeated": 0, "no_accession": 0, "licences": Counter()}
    seen: set[str] = set()
    with open(path, "rb") as fh:
        for rec in extra.records(extra.decode_line(one) for raw in fh for one in raw.splitlines()):
            f = extra.fields(rec)
            out["records"] += 1
            terms = extra.record_terms(rec)
            if not terms:
                out["no_licence"] += 1
            elif not extra.terms_ok(rec, licence):
                out["bad_terms"] += 1
            for t in terms:
                out["licences"][libei.classify(t)] += 1
            acc = accession(f)
            if not acc:
                out["no_accession"] += 1
            elif acc in seen:
                out["repeated"] += 1
            else:
                seen.add(acc)
    return out


def audit_cache(cache: Path, notes: list[str] | None = None) -> tuple[list[str], list[str], dict]:
    """(report lines, problems, kept per package id); `notes` collects what is only worth reading for a folder written by `librerie_extra.prepare`."""
    lines, problems, kept = [], [], {}
    notes = notes if notes is not None else []
    pv = cache / "provenance.json"
    if not pv.is_file():
        return lines, [f"{pv}: not found"], kept
    prov = json.loads(pv.read_text(encoding="utf-8"))
    lines += ["| Package | Licence | Records | Bad terms | No licence line | Repeated accessions | No accession | Source files |", "|---|---|---|---|---|---|---|---|"]
    for pid, p in sorted(prov.get("packages", {}).items()):
        mgf = cache / p["file"]
        if not mgf.is_file():
            problems.append(f"{pid}: {p['file']} is missing")
            continue
        a = audit_package(mgf, p["licence"])
        kept[pid] = a["records"]
        lines.append(f"| {pid} | {p['licence']} | {a['records']} | {a['bad_terms']} | {a['no_licence']} | {a['repeated']} | {a['no_accession']} | {len(p['sources'])} |")
        if a["records"] != p["records"]:
            problems.append(f"{pid}: provenance says {p['records']} records, the file holds {a['records']}")
        if a["bad_terms"]:
            problems.append(f"{pid}: {a['bad_terms']} kept records carry terms that are not {p['licence']}")
        if a["no_licence"]:
            problems.append(f"{pid}: {a['no_licence']} kept records have no licence line (the builder writes one for each)")
        if a["repeated"]:
            notes.append(f"{pid}: {a['repeated']} accessions repeat (the builder merges repeats with --dedup; not a licence problem)")
        for s in p["sources"]:
            if not s.get("sha256"):
                problems.append(f"{pid}: source {s.get('file')} has no checksum")
    return lines, problems, kept


def audit_catalog(cat: dict, kept: dict) -> tuple[list[str], list[str]]:
    """Licence classes of every catalog entry (problem when not free) and the contributor counts next to the rebuilt ones (listed only)."""
    lines, problems = ["| Package | Spectra | Licence classes | Contributors (catalog) |", "|---|---|---|---|"], []
    for lib in cat.get("libraries", cat.get("packages", [])):
        classes = Counter()
        for lic, n in (lib.get("licenses") or {}).items():
            c = libei.classify(lic)
            classes[c] += n
            if c not in FREE and lic != dimspec.LICENCE:
                problems.append(f"catalog {lib.get('id')}: {n} records under «{lic}» ({c}), which no package may hold")
        contrib = ", ".join(f"{k} {v}" for k, v in (lib.get("contributors") or {}).items())
        lines.append(f"| {lib.get('id')} | {lib.get('spectra')} | {', '.join(f'{c} {n}' for c, n in classes.items())} | {contrib} |")
        if not lib.get("license_file"):
            problems.append(f"catalog {lib.get('id')}: no LICENSE.txt in the entry")
    if kept:
        lines += ["", "Rebuilt from the sources (before dedup): " + ", ".join(f"{k} {v}" for k, v in sorted(kept.items()))]
    return lines, problems


def load_catalog(where: str) -> dict:
    if where.startswith("https://"):
        req = urllib.request.Request(where, headers={"User-Agent": "mzlab-ci"})
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.load(r)
    return json.loads(Path(where).read_text(encoding="utf-8"))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--build", action="store_true", help="download and filter the sources into a temporary folder, then audit it")
    ap.add_argument("--cache", type=Path, help="audit a folder that `librerie_extra.prepare` wrote")
    ap.add_argument("--catalog", help="a catalogo.json file or https URL")
    a = ap.parse_args()
    if not (a.build or a.cache):
        ap.error("give --build or --cache DIR")
    text, problems, notes = ["# Audit of the published GNPS and MSnLib builds", ""], [], []
    with tempfile.TemporaryDirectory(prefix="mzlab-build-audit-") as tmp:
        cache = a.cache
        if a.build:
            cache = Path(tmp)
            try:
                extra.prepare(cache)
            except (SystemExit, OSError) as e:
                problems.append(f"the sources could not be rebuilt: {e}")
        lines, p, kept = audit_cache(cache, notes) if cache else ([], [], {})
        text += ["## Sources against the filtered files", ""] + lines + [""]
        problems += p
    if a.catalog:
        try:
            lines, p = audit_catalog(load_catalog(a.catalog), kept)
            text += ["## Published catalog", ""] + lines + [""]
            problems += p
        except (OSError, ValueError) as e:                 # the catalog ships in the release site zip; Pages may not serve it
            notes.append(f"the catalog could not be read ({e}); pass a catalogo.json from the release site zip with --catalog FILE")
    text += ["## Notes", ""] + ([f"- {n}" for n in notes] or ["None."]) + [""]
    text += ["## Problems", ""] + ([f"- {p}" for p in problems] or ["None."])
    out = "\n".join(text)
    print(out)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as fh:
            fh.write(out + "\n")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
