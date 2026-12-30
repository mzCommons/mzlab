#!/usr/bin/env python3
"""Compare the synthetic .raw set of mzlab-rawsynth with msconvert (#5895, step 3). Runs on a computer with Docker and Rust (the owner's Mac).

Usage: python3 tools/rawsynth_msconvert.py [FOLDER] [--image IMAGE] [--platform PLATFORM] [--no-docker]
1. `cargo run -p mzlab-rawsynth --example write_set -- FOLDER` writes about ten small .raw files and set.json (invented numbers).
2. `tools/raw_layout_check.py` walks the blocks of each file.
3. msconvert in Docker converts each file twice: FOLDER/msconvert/spectra (vendor centroids, SIM and SRM scans as spectra, which is what mzLab writes) and
   FOLDER/msconvert/traces (default settings: SIM and SRM scans as chromatograms). Its whole output goes to NAME.log beside each mzML.
   The first run downloads the image, a few GB.
4. `mzlab-cli file convert` writes FOLDER/mzlab/NAME.mzML.
5. `examples/mzml_compare.rs` compares the spectra (levels, precursors, points, m/z, intensity) with the first conversion and the chromatograms with the
   second; `tools/raw_filter_compare.py` compares the filter strings of the first.
The report goes to FOLDER/report.json and to stdout, one line per file. A difference in what the two programs choose to write (`KNOWN`) counts as agreement
only when it is exactly the one described. Exit 0 when msconvert opens every file outside `REFUSED` and every pair agrees, 1 otherwise, 2 when a tool is missing.
`--no-docker` reuses the msconvert files already in FOLDER/msconvert.
"""
import argparse
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGE = "proteowizard/pwiz-skyline-i-agree-to-the-vendor-licenses"
PASSES = {"spectra": ["--filter", "peakPicking vendor msLevel=1-", "--simAsSpectra", "--srmAsSpectra"], "traces": []}
# (file, part): (why the programs write different things, the lines of mzml_compare that say so and nothing else)
LCQ = ("msconvert centroids the profile surveys, which hold no centroids of the instrument, and mzLab keeps the profile",
       ["spectra with another number of points: 3"])
KNOWN = {
    ("lcq_v62", "spectra"): LCQ,
    ("lcq_v47", "spectra"): LCQ,
    ("exploris_variants_v66", "traces"): (
        "msconvert also writes the SIM scan as one chromatogram per window",
        ["chromatograms paired: 1; only in A: 3; only in B: 0; with another number of points: 0"],
    ),
    ("exploris_uv_v66", "traces"): (
        "msconvert calls the two UV channels emission chromatograms and leaves the values in the thousandths of mAU of the file",
        ["chromatograms paired: 1; only in A: 2; only in B: 2; with another number of points: 0"],
    ),
    ("exploris_pda_v66", "spectra"): (
        "msconvert also writes the 20 diode-array spectra, mzLab keeps them as a trace and a map",
        ["spectra paired by position: 6; only in A: 20; only in B: 0"],
    ),
    ("exploris_pda_v66", "traces"): (
        "the diode-array trace is the mean of the 21 wavelengths in counts for msconvert, their sum in mAU for mzLab",
        ["chromatogram intensity: 26 compared, 15 over the tolerance 1e-6 relative, largest 9.790e-1 relative"],
    ),
}
# the files msconvert does not open (its error, why the set keeps them): a reader that opens one proves nothing about the format
REFUSED = {
    "lcq_v17": ("Thermo RAW file reports IsError", "msconvert refuses this file: it only tests the paths of mzLab's reader, it is not evidence for version 17"),
}
# the lines of mzml_compare that decide its verdict, as they are when nothing differs
SAME = re.compile(
    r"spectra paired by [a-z ]+: \d+; only in A: 0; only in B: 0"
    r"|ms level differs: 0; polarity differs: 0"
    r"|precursors: 0 spectra with another number of precursors; charge differs 0, .*"
    r"|spectra with another number of points: 0"
    r"|spectra with a point over the m/z tolerance: 0"
    r"|[a-z/ ]+: \d+ compared, 0 over the tolerance .*"
    r"|chromatograms paired: \d+; only in A: 0; only in B: 0; with another number of points: 0"
    r"|A: .*|verdict: .*"
)


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    print("$", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, capture_output=True, text=True, check=False, **kw)


def tail(text: str, lines: int = 6) -> str:
    return "\n".join(text.strip().splitlines()[-lines:])


def have_image(image: str, platform: str) -> bool:
    """The image is here, downloaded now (with its progress on the screen) if it was not."""
    if run(["docker", "image", "inspect", image]).returncode == 0:
        return True
    cmd = ["docker", "pull", "--platform", platform, image]
    print("$", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, stdout=sys.stderr, check=False).returncode == 0


def msconvert(folder: Path, name: str, part: str, image: str, platform: str) -> tuple[bool, str]:
    """One file through msconvert in Docker; (it ended well and an mzML came out, the last lines of its output)."""
    out = folder / "msconvert" / part / (Path(name).stem + ".mzML")
    out.unlink(missing_ok=True)
    cmd = ["docker", "run", "--rm", "--platform", platform, "-e", "WINEDEBUG=-all", "-v", f"{folder}:/data", image,
           "wine", "msconvert", f"/data/{name}", "--mzML", "--zlib", *PASSES[part], "-o", f"/data/msconvert/{part}"]
    p = run(cmd)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.with_suffix(".log").write_text(p.stdout + p.stderr)
    return p.returncode == 0 and out.is_file(), tail(p.stdout + p.stderr, 12)


def judge(stem: str, part: str, code: int, text: str) -> tuple[str, str]:
    """`equal`, `known` or `DIFFERENT`, and why, from the output of mzml_compare."""
    if code == 0:
        return "equal", ""
    odd = [line for line in text.splitlines() if not SAME.fullmatch(line)]
    why, lines = KNOWN.get((stem, part), ("", None))
    return ("known", why) if code == 1 and odd == lines else ("DIFFERENT", "; ".join(odd))


def refused(stem: str, logs: list[str]) -> str:
    """Why msconvert may refuse this file, when every pass ended with the error that `REFUSED` names; empty otherwise."""
    error, why = REFUSED.get(stem, ("", ""))
    return why if why and logs and all(error in log for log in logs) else ""


def compare_pair(cargo: list[str], folder: Path, stem: str) -> dict:
    """The two comparisons of one file and its filter strings."""
    ours, row = folder / "mzlab" / f"{stem}.mzML", {}
    for part, kind in (("spectra", "spectra"), ("traces", "chromatograms")):
        theirs = folder / "msconvert" / part / f"{stem}.mzML"
        c = run([*cargo, "-p", "mzlab-core", "--example", "mzml_compare", "--", str(theirs), str(ours), "--f32", "--only", kind])
        verdict, why = judge(stem, part, c.returncode, c.stdout.strip())
        row[part] = {"verdict": verdict, "why": why, "compare": tail(c.stdout or c.stderr, 30)}
    fc = run([sys.executable, str(ROOT / "tools" / "raw_filter_compare.py"), str(ours), str(folder / "msconvert" / "spectra" / f"{stem}.mzML"), "--json"])
    row["filters_exit"], row["filters"] = fc.returncode, fc.stdout.strip()
    return row


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", nargs="?", default="rawsynth-set")
    ap.add_argument("--image", default=IMAGE)
    ap.add_argument("--platform", default="linux/amd64", help="Docker platform of the image (msconvert runs under wine on amd64)")
    ap.add_argument("--no-docker", action="store_true", help="reuse FOLDER/msconvert")
    a = ap.parse_args()
    folder = Path(a.folder).resolve()
    if not shutil.which("cargo") or (not a.no_docker and not shutil.which("docker")):
        print("cargo and docker are needed", file=sys.stderr)
        return 2
    if not a.no_docker and not have_image(a.image, a.platform):
        print(f"Docker cannot get {a.image}: is Docker running?", file=sys.stderr)
        return 2
    cargo = ["cargo", "run", "-q", "--manifest-path", str(ROOT / "Cargo.toml")]
    p = run([*cargo, "-p", "mzlab-rawsynth", "--example", "write_set", "--", str(folder)])
    if p.returncode:
        print(p.stderr, file=sys.stderr)
        return 2
    files = json.loads((folder / "set.json").read_text())
    p = run([*cargo, "--profile", "cli", "-p", "mzlab-cli", "--", "file", "convert", str(folder), "--out", str(folder / "mzlab"), "--fresh"])
    if p.returncode:
        print(tail(p.stderr), file=sys.stderr)
    report, bad = [], 0
    for f in files:
        name, stem = f["name"], Path(f["name"]).stem
        row = {"name": name, "what": f["what"]}
        layout = run([sys.executable, str(ROOT / "tools" / "raw_layout_check.py"), str(folder / name)])
        row["layout"], row["layout_check"] = layout.returncode == 0, layout.stdout.strip()
        done = {}
        for part in PASSES:
            if a.no_docker:
                done[part] = (folder / "msconvert" / part / f"{stem}.mzML").is_file()
            else:
                done[part], row[f"msconvert_log_{part}"] = msconvert(folder, name, part, a.image, a.platform)
        row["msconvert"] = all(done.values())
        row["mzlab"] = (folder / "mzlab" / f"{stem}.mzML").is_file()
        if row["msconvert"] and row["mzlab"]:
            row |= compare_pair(cargo, folder, stem)
        verdicts = [row.get(part, {}).get("verdict", "-") for part in PASSES]
        ok = row["layout"] and all(v in ("equal", "known") for v in verdicts) and row.get("filters_exit") == 0
        no = "" if any(done.values()) else refused(stem, [row.get(f"msconvert_log_{part}", "") for part in PASSES])
        ok = ok or bool(no and row["layout"] and row["mzlab"])
        bad += not ok
        report.append(row)
        print(f"{'ok ' if ok else 'BAD'} {name}: layout={'yes' if row['layout'] else 'no'} msconvert={'yes' if row['msconvert'] else 'no'} "
              f"spectra={verdicts[0]} chromatograms={verdicts[1]} filters={row.get('filters_exit', '-')}")
        if no:
            row["refused"] = no
            print("    " + no)
            continue
        for part in PASSES:
            why = row.get(part, {}).get("why") or ("" if done[part] else row.get(f"msconvert_log_{part}", ""))
            if why:
                print("    " + why.replace("\n", "\n    "))
    (folder / "report.json").write_text(json.dumps(report, indent=1) + "\n")
    print(f"report: {folder / 'report.json'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
