"""Reconcile local, original MSnLib and GNPS MGF files with the package builder's provenance.json.

    python tools/librerie_audit_fonti.py CACHE/provenance.json ORIGINALS [--massbank ZIP] [--catalog catalogo.json] [--ledger NEW.jsonl]

ORIGINALS contains the files named in the provenance (before filtering). No network or extraction.
The JSON summary counts input peak lines, before Rust parsing and cleaning. Identifier overlap
uses exact supplied InChIKeys and InChIs separately, in package order. Never add the two counts.
The optional private ledger identifies records by source hash, ordinal and accession digest.
MGF offsets are byte ranges including the END IONS line terminator. For MassBank, member is
the zero-based ZIP directory position. Record hashes refer to the unmodified bytes in either case.
Exit 1 for mismatches or missing inputs, 2 for invalid arguments or unreadable manifests.
"""
import argparse
from collections import Counter, defaultdict
from contextlib import nullcontext
import hashlib
import json
from pathlib import Path
import re
import sys
import zipfile

import librerie_ampliate as expanded
import librerie_extra as extra
import librerie_pacchetti as packages
from library_build_audit import accession

BASE = ("massbank", "msnlib", "gnps")
MEASURED = (*BASE, "msnlib-single", "msnlib-best", "msnlib-same")
PSEUDO = "msnlib-pseudo"
LABELS = {"MassBank Europe": "massbank", "MSnLib": "msnlib", "GNPS": "gnps"}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def mgf_records(stream):
    """Match extra.records, also exposing interrupted records and retaining original line endings."""
    start = offset = 0
    buf = bytearray()
    for chunk in stream:
        for line in chunk.splitlines(keepends=True):
            marker = extra.decode_line(line).strip().upper()
            if marker == "BEGIN IONS":
                if buf:
                    yield start, buf, False
                start = offset
                buf = bytearray(line)
            elif buf:
                buf.extend(line)
                if marker == "END IONS":
                    yield start, buf, True
                    buf = bytearray()
            offset += len(line)
    if buf:
        yield start, buf, False


def classify(kind, pol, fields, record):
    """First failed baseline gate and optional destination. Follow the builder's precedence."""
    if not pol:
        return "skipped_polarity", "polarity", None
    msn = kind == "msnlib"
    terms = "CC-BY-4.0" if msn else "CC0-1.0"
    if (extra.keep_msnlib if msn else extra.keep_gnps)(fields, record):
        if not extra.terms_ok(record, terms):
            return "refused_terms", "terms", None
        return "kept", "baseline", kind
    if not extra.ms2(fields):
        reason = "level"
    elif not extra.precursor(fields) > 0:
        reason = "precursor"
    elif not extra.has_peaks(record):
        reason = "no_peak_lines"
    elif not msn:
        reason = "quality"
    elif fields.get("SPECTYPE", "").upper() not in expanded.TYPES:
        reason = "unknown_type"
    elif not extra.terms_ok(record, terms):
        reason = "optional_terms"
    else:
        tag, _ = expanded.TYPES[fields["SPECTYPE"].upper()]
        return "skipped_filter", tag, "msnlib-" + tag
    return "skipped_filter", reason, None


def identifiers(fields):
    key = extra.key_of(fields).upper()
    if re.fullmatch(r"[A-Z]{14}-[A-Z]{10}-[A-Z]", key):
        yield "inchikey", key
    inchi = extra.clean_value(fields.get("INCHI"))
    if re.match(r"^InChI=1S?/.+", inchi):
        yield "inchi", inchi


class Audit:
    def __init__(self, ledger):
        self.ledger = ledger
        self.errors = []
        self.files = []
        self.sources = {}
        self.stages = defaultdict(Counter)
        self.groups = defaultdict(Counter)
        self.ids = defaultdict(set)

    def record(self, kind, pol, reason, group, peaks, fields, raw, location):
        counts = self.stages[kind, pol, reason]
        counts["records"] += 1
        counts["peak_lines"] += peaks
        if group:
            supplied = list(identifiers(fields))
            stats = self.groups[group, pol]
            stats["records"] += 1
            stats["peak_lines"] += peaks
            stats["unresolved"] += not supplied
            for namespace, identifier in supplied:
                self.ids[group, pol, namespace].add(hashlib.sha256(identifier.encode()).digest())
        if self.ledger:
            acc = accession(fields)
            row = {**location, "source": kind, "polarity": pol, "reason": reason, "group": group,
                   "peak_lines": peaks, "record_sha256": digest(raw),
                   "accession_sha256": digest(acc.encode()) if acc else None}
            print(json.dumps(row, sort_keys=True), file=self.ledger)

    def coverage(self):
        rows = []
        for pol in ("pos", "neg"):
            previous = defaultdict(set)
            for group in (*MEASURED, PSEUDO):
                if (group, pol) not in self.groups:
                    continue
                row = {"group": group, "polarity": pol, **self.groups[group, pol]}
                for namespace in ("inchikey", "inchi"):
                    ids = self.ids[group, pol, namespace]
                    overlap = len(ids & previous[namespace])
                    row[namespace] = {"distinct": len(ids), "shared_with_earlier": overlap, "additional": len(ids) - overlap}
                    if group != PSEUDO:
                        previous[namespace].update(ids)
                rows.append(row)
        return rows

    def check_file(self, path, expected, kind):
        info = {"source": kind, "expected_sha256": expected, "sha256": None}
        self.files.append(info)
        try:
            info["sha256"] = packages.sha256_file(path)
        except OSError:
            self.errors.append(f"{kind}: missing or unreadable input {expected}")
            return False
        if info["sha256"] != expected:
            self.errors.append(f"{kind}: checksum mismatch for {expected}")
            return False
        return True

    def mgf(self, path, kind, source):
        sha = source["sha256"]
        if not self.check_file(path, sha, kind):
            return
        match = extra.MSNLIB_FILE.search(path.name) if kind == "msnlib" else None
        counts = Counter()
        with path.open("rb") as stream:
            for ordinal, (offset, raw, complete) in enumerate(mgf_records(stream)):
                lines = [extra.decode_line(line) for line in raw.splitlines()]
                fields = extra.fields(lines if complete else lines + [""])
                pol = match.group(1) if match else extra.polarity(fields)
                peaks = sum(s[:1].isdigit() for s in lines[1:])
                if complete:
                    gate, reason, group = classify(kind, pol, fields, lines)
                    counts["raw"] += 1
                    counts[gate] += 1
                    counts["skipped"] += gate in ("skipped_polarity", "skipped_filter")
                else:
                    reason, group = "incomplete", None
                    counts["incomplete"] += 1
                self.record(kind, pol, reason, group, peaks, fields, raw,
                            {"source_sha256": sha, "ordinal": ordinal, "offset": offset, "length": len(raw)})
        self.files[-1]["baseline"] = counts
        for key in (*extra.COUNT_KEYS, "kept"):
            if counts[key] != source.get(key):
                self.errors.append(f"{kind}: {key} mismatch for {sha}")

    def massbank(self, path):
        if not self.check_file(path, packages.ZIP_SHA256, "massbank"):
            return
        with zipfile.ZipFile(path) as archive:
            for i, member in enumerate(archive.infolist()):
                name = member.filename.rsplit("/", 1)[-1]
                if member.is_dir() or not (name.startswith("MSBNK-") and name.endswith(".txt")):
                    continue
                raw = archive.read(member)
                text = raw.decode("utf-8", "replace")
                kept = packages.keep(text)
                mode = packages._ms(text, "ION_MODE") or ""
                pol = {"POSITIVE": "pos", "NEGATIVE": "neg"}.get(mode.upper())
                if kept:
                    reason = "ei" if kept[0] == "ei" else "baseline"
                elif packages.licence_of(text) not in packages.KEEP_LICENSES:
                    reason = "terms"
                else:
                    reason = "technical"
                fields = {"ACCESSION": packages._field(text, "ACCESSION:"), "INCHI": packages._field(text, "CH$IUPAC:")}
                key = re.search(r"^CH\$LINK:\s*INCHIKEY\s+(\S+)", text, re.M)
                if key:
                    fields["INCHIKEY"] = key.group(1)
                peaks = sum(line.lstrip()[:1].isdigit() for line in text.partition("PK$PEAK:")[2].splitlines())
                self.record("massbank", pol, reason, "massbank" if reason == "baseline" else None, peaks,
                            fields, raw, {"source_sha256": packages.ZIP_SHA256, "member": i})

    def inputs(self, manifest, directory):
        if manifest["pin"] != extra.pin() or manifest.get("profile") not in (None, expanded.PROFILE):
            self.errors.append("unknown source policy or profile")
            return
        entries = manifest["packages"]
        for kind in ("msnlib", "gnps"):
            pos, neg = (entries.get(f"{kind}-{pol}", {}) for pol in ("pos", "neg"))
            files = pos.get("sources")
            if not files or files != neg.get("sources"):
                self.errors.append(f"{kind}: missing or inconsistent source list")
                continue
            self.sources[kind] = files
            seen = set()
            for source in files:
                name = source["file"]
                if not name or Path(name).name != name or name in seen or not re.fullmatch("[a-f0-9]{64}", source["sha256"]):
                    self.errors.append(f"{kind}: invalid or duplicate source entry")
                    continue
                seen.add(name)
                path = directory / name
                if path.is_symlink() or not path.is_file():
                    self.errors.append(f"{kind}: missing or unsafe input {source['sha256']}")
                    continue
                self.mgf(path, kind, source)
        groups = (*MEASURED[1:], PSEUDO) if manifest.get("profile") else BASE[1:]
        for group in groups:
            for pol in ("pos", "neg"):
                key = f"{group}-{pol}"
                entry = entries.get(key, {})
                if entry and entry.get("sources") != self.sources.get(group.split("-")[0]):
                    self.errors.append(f"{key}: inconsistent provenance")
                if entry.get("records", 0) != self.groups.get((group, pol), {}).get("records", 0):
                    self.errors.append(f"{key}: record count mismatch")

    def compare(self, catalog, massbank):
        """Report net differences only. Contributor totals cannot attribute individual parser or merge losses."""
        rows = []
        seen = set()
        for pkg in catalog["libraries"]:
            key = pkg["id"]
            group, _, pol = key.rpartition("-")
            if pol not in ("pos", "neg") or group not in ("mzlab", "mzlab-expanded", *MEASURED[3:]):
                continue
            if key in seen:
                self.errors.append(f"{key}: duplicate package")
            seen.add(key)
            counts = pkg["contributors"]
            if sum(counts.values()) != pkg["spectra"]:
                self.errors.append(f"{key}: contributor sum mismatch")
            for label, src in LABELS.items():
                if src == "massbank" and not massbank:
                    continue
                if group.startswith("msnlib-"):
                    if src != "msnlib":
                        continue
                    src = group
                before = self.groups.get((src, pol), {}).get("records", 0)
                after = counts.get(label, 0)
                if after > before or after < 0 or (before and label not in counts):
                    self.errors.append(f"{key}: inconsistent contributor {label}")
                rows.append({"package": key, "source": src, "before_build": before, "published": after,
                             "net_removed": before - after})
        if not rows:
            self.errors.append("no comparable packages")
        return rows


def audit(manifest, directory, *, ledger=None, massbank=None, catalog=None):
    a = Audit(ledger)
    if massbank:
        a.massbank(massbank)
    a.inputs(manifest, directory)
    comparison = a.compare(catalog, massbank) if catalog is not None else None
    return {"schema": "library-source-audit/1", "policy": manifest["pin"], "profile": manifest.get("profile"),
            "msnlib_release": extra.MSNLIB_DOI, "massbank_release": packages.VERSION if massbank else None,
            "files": a.files,
            "stages": [{"source": src, "polarity": pol, "reason": reason, **counts}
                       for (src, pol, reason), counts in a.stages.items()],
            "coverage": a.coverage(), "catalog": comparison, "errors": a.errors}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("provenance", type=Path)
    parser.add_argument("originals", type=Path)
    parser.add_argument("--massbank", type=Path)
    parser.add_argument("--catalog", type=Path)
    parser.add_argument("--ledger", type=Path)
    args = parser.parse_args()
    try:
        prov = json.loads(args.provenance.read_text(encoding="utf-8"))
        catalog = json.loads(args.catalog.read_text(encoding="utf-8")) if args.catalog else None
        with args.ledger.open("x", encoding="utf-8") if args.ledger else nullcontext() as ledger:
            report = audit(prov, args.originals, ledger=ledger, massbank=args.massbank, catalog=catalog)
    except (OSError, ValueError, TypeError, KeyError, AttributeError, zipfile.BadZipFile) as exc:
        print(f"Cannot audit inputs: {exc}", file=sys.stderr)
        return 2
    print(json.dumps(report, sort_keys=True))
    return int(bool(report["errors"]))


if __name__ == "__main__":
    sys.exit(main())
