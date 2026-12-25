#!/usr/bin/env python3
"""The mzPeak archives that `mzlab-cli file mzpeak` writes, checked by the validator of the format (queue row MZPEAK-VALIDATOR): from the synthetic file
of every reader family, an MS3 run that says little of itself and the example mzML of the page, or from the FILES given. An error fails; a warning (a SHOULD of the specification) is
only listed, once for each rule.

Usage: python3 tools/mzpeak_out_validate.py [FILES...] [--cli PATH] [--work DIR] [--json]
Needs `mzpeak-validate` (pip install, see INSTALL); exit 0 = no error, 1 = errors, 2 = the validator is missing."""
import argparse
import base64
import json
import shutil
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tests"))
sys.path.insert(0, str(ROOT / "tools"))
# MIT, by O. Kohlbacher: the engine of www.mzpeak.org/validator, at the commit of its profile for the draft 0.9
INSTALL = "git+https://github.com/okohlbacher/mzPeakValidator@99a3187010a28b397624e2da0b5857e56025a61c"


def stages(to: Path) -> Path:
    """An MS1, its MS2 and its MS3 with invented values, and as little of the file and of the instrument as an mzML can say."""
    def cv(acc, name, value=""):
        return f'<cvParam cvRef="MS" accession="{acc}" name="{name}" value="{value}"/>'

    def array(term, name, values):
        text = base64.b64encode(struct.pack(f"<{len(values)}d", *values)).decode()
        kind = cv("MS:1000523", "64-bit float") + cv("MS:1000576", "no compression") + cv(term, name)
        return f'<binaryDataArray encodedLength="{len(text)}">{kind}<binary>{text}</binary></binaryDataArray>'

    def scan(k):
        up = "" if k == 1 else (
            f'<precursorList count="1"><precursor spectrumRef="scan={k - 1}"><isolationWindow>{cv("MS:1000827", "isolation window target m/z", 700 - k * 100)}</isolationWindow>'
            f'<activation>{cv("MS:1000133", "collision-induced dissociation")}</activation></precursor></precursorList>')
        arrays = array("MS:1000514", "m/z array", [100.5, 200.25]) + array("MS:1000515", "intensity array", [1.0, 2.0])
        return (f'<spectrum index="{k - 1}" id="scan={k}" defaultArrayLength="2">{cv("MS:1000511", "ms level", k)}{cv("MS:1000127", "centroid spectrum")}{up}'
                f'<binaryDataArrayList count="2">{arrays}</binaryDataArrayList></spectrum>')
    step = '<processingMethod order="0" softwareRef="S"/>'
    to.write_text(
        '<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><fileDescription><fileContent/></fileDescription><softwareList count="1"><software id="S" version="1"/></softwareList>'
        '<instrumentConfigurationList count="1"><instrumentConfiguration id="I"><componentList count="1"><detector order="1"/></componentList></instrumentConfiguration></instrumentConfigurationList>'
        f'<dataProcessingList count="2"><dataProcessing id="D">{step}</dataProcessing><dataProcessing id="D">{step}</dataProcessing></dataProcessingList>'
        '<run id="R" defaultInstrumentConfigurationRef="I" startTimeStamp="2026-01-02T03:04:05"><spectrumList count="3" defaultDataProcessingRef="D">'
        f'{"".join(map(scan, (1, 2, 3)))}</spectrumList></run></mzML>', encoding="utf-8")
    return to


def inputs(work: Path) -> list[Path]:
    from mzml_out_validate import FAMILIES
    from test_lettori_parita import create
    made = [Path(create(f, work / f"in_{f}")) for f in FAMILIES]
    return made + [stages(work / "stages.mzML")] + sorted((ROOT / "mzlab/web/esempi").glob("*.mzML"))


def check(cli: str, tool: str, src: Path, out: Path) -> list[dict]:
    """The errors and warnings of the archives made from `src`."""
    r = subprocess.run([cli, "file", "mzpeak", str(src), "--out", str(out), "--force"], capture_output=True, encoding="utf-8")
    made = sorted(out.glob("*.mzpeak"))
    if r.returncode not in (0, 3) or not made:
        raise SystemExit(f"{src.name}: no archive: {r.stderr[-1500:]}")
    rows = []
    for f in made:
        doc = f.with_suffix(".json")
        doc.unlink(missing_ok=True)
        r = subprocess.run([tool, str(f), "--json", str(doc)], capture_output=True, encoding="utf-8")
        if r.returncode not in (0, 1) or not doc.exists():
            raise SystemExit(f"{f.name}: the validator failed: {r.stderr[-1500:]}")
        found = json.loads(doc.read_text(encoding="utf-8"))["findings"]
        rows += [{"file": f.name, "level": x["level"], "rule": x["ruleId"], "message": x["message"]} for x in found if x["level"] in ("error", "warning")]
        # the exit code is the verdict of the tool: it must not say less than its list
        if r.returncode and not any(x["level"] == "error" for x in found):
            rows.append({"file": f.name, "level": "error", "rule": "exit", "message": r.stdout[-500:]})
    return rows


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("files", nargs="*", type=Path, help="files to write as mzPeak (default: the synthetic families and the examples)")
    ap.add_argument("--cli", default=str(ROOT / "target/release/mzlab-cli"), help="the mzlab-cli to run (default: the release build)")
    ap.add_argument("--work", default=str(ROOT / "target/mzpeak-out-validate"), help="work folder")
    ap.add_argument("--json", action="store_true", help="one JSON document on stdout")
    a = ap.parse_args()
    tool = shutil.which("mzpeak-validate")
    if not tool:
        print(f"missing: mzpeak-validate (python -m pip install '{INSTALL}')", file=sys.stderr)
        return 2
    work = Path(a.work)
    files = a.files or inputs(work)
    with ThreadPoolExecutor(3) as pool:
        rows = [x for one in pool.map(lambda k: check(a.cli, tool, files[k], work / f"out_{k}"), range(len(files))) for x in one]
    bad = sum(x["level"] == "error" for x in rows)
    if a.json:
        print(json.dumps({"schema": "mzpeak_out_validate/1", "files": len(files), "errors": bad, "findings": rows}, indent=1))
    else:
        for level, rule in sorted({(x["level"], x["rule"]) for x in rows}):
            same = [x for x in rows if (x["level"], x["rule"]) == (level, rule)]
            shown = same if level == "error" else same[:1]
            print(*(f"{level.upper()} {x['file']}: {x['message']} ({rule}; {len({s['file'] for s in same})} file(s))" for x in shown), sep="\n")
        print(f"{bad} error(s) over {len(files)} files", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
