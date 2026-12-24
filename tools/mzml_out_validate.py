#!/usr/bin/env python3
"""The mzML that `mzlab-cli file convert` writes from the synthetic file of every reader family, in both compressions, checked by the PSI tools
(queue row MZML-OUT-VALIDATE): the current schemas (`mzML1.1.3_idx.xsd` with `mzML1.1.1.xsd`, and the older `mzML1.1.2_idx.xsd`), the OpenMS
semantic validator (`pyopenms.MzMLFile().isSemanticallyValid`: the PSI mapping file and CV bundled with OpenMS) and, when `--java JAR` names a
built HUPO-PSI mzML validator, that one too. A finding listed in KNOWN (with its reason) is reported but does not fail.

Usage: python3 tools/mzml_out_validate.py [--cli PATH] [--work DIR] [--java JAR] [--json]
Needs xmllint and `pip install pyopenms`; exit 0 = no unexplained finding, 1 = findings, 2 = a tool is missing."""
import argparse
import json
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
sys.path.insert(0, str(ROOT / "tools"))
FAMILIES = ["mzxml", "agilent", "waters", "shimadzu", "sciex", "thermo", "bruker", "andi"]
XSD_BASE = "https://raw.githubusercontent.com/HUPO-PSI/mzML/47c499dad822c63e86c0c2d030ccfffa9f6c28f5/schema/schema_1.1/"
INDEXED = ["mzML1.1.3_idx.xsd", "mzML1.1.2_idx.xsd"]
# (family, text in the finding): why it stays
KNOWN = {
    ("shimadzu", "sourcefile_must"): "the PSI-MS CV has no file format term for the GCMSsolution .qgd file: the source names no format",
}


def schemas(work: Path) -> Path:
    d = work / "xsd"
    d.mkdir(parents=True, exist_ok=True)
    for n in INDEXED + ["mzML1.1.1.xsd", "mzML1.1.0.xsd"]:
        if not (d / n).exists():
            with urllib.request.urlopen(XSD_BASE + n, timeout=60) as r:
                (d / n).write_bytes(r.read())
    return d


def convert(cli: str, work: Path, fam: str, compression: str) -> Path:
    from test_lettori_parita import create
    ds = create(fam, work / f"in_{fam}")
    out = work / f"out_{fam}_{compression}"
    r = subprocess.run([cli, "file", "convert", str(ds), "--out", str(out), "--fresh", "--workers", "1", "--compression", compression],
                       capture_output=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{fam} {compression}: convert failed: {r.stderr[-1500:]}")
    return next(out.glob("*.mzML"))


def findings(path: Path, xsd: Path, java: str | None) -> list[str]:
    import pyopenms
    out = []
    for x in INDEXED:
        r = subprocess.run(["xmllint", "--noout", "--huge", "--schema", str(xsd / x), str(path)], capture_output=True, encoding="utf-8")
        out += [f"xsd {x}: {line}" for line in r.stderr.splitlines() if r.returncode and "validates" not in line]
    ok, errors, warnings = pyopenms.MzMLFile().isSemanticallyValid(str(path))[:3]
    out += [f"openms: {e}" for e in errors]
    if java:
        r = subprocess.run(["java", "-jar", java, str(path)], capture_output=True, encoding="utf-8")
        out += [f"java: {line}" for line in (r.stdout + r.stderr).splitlines() if "ERROR" in line.upper()]
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--cli", default=str(ROOT / "target/release/mzlab-cli"), help="the mzlab-cli to run (default: the release build)")
    ap.add_argument("--work", default=str(ROOT / "target/mzml-out-validate"), help="work folder")
    ap.add_argument("--java", help="the jar of the HUPO-PSI mzML validator, when built")
    ap.add_argument("--json", action="store_true", help="one JSON document on stdout")
    a = ap.parse_args()
    missing = [t for t in ("xmllint",) if not shutil.which(t)]
    try:
        import pyopenms  # noqa: F401
    except ImportError:
        missing.append("pyopenms")
    if missing:
        print(f"missing: {', '.join(missing)}", file=sys.stderr)
        return 2
    work = Path(a.work)
    xsd = schemas(work)
    rows, bad = [], 0
    for fam in FAMILIES:
        for comp in ("standard", "smallest"):
            for f in findings(convert(a.cli, work, fam, comp), xsd, a.java):
                why = next((w for (k, t), w in KNOWN.items() if k == fam and t in f), None)
                bad += why is None
                rows.append({"family": fam, "compression": comp, "finding": f, "known": why})
    if a.json:
        print(json.dumps({"schema": "mzml_out_validate/1", "findings": rows, "unexplained": bad}, indent=1))
    else:
        for r in rows:
            print(f"{'KNOWN' if r['known'] else 'ERROR'} {r['family']}/{r['compression']}: {r['finding']}" + (f" ({r['known']})" if r["known"] else ""))
        print(f"{bad} unexplained finding(s) over {len(FAMILIES) * 2} files", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
