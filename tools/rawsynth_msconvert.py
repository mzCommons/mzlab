#!/usr/bin/env python3
"""Compare the synthetic .raw set of mzlab-rawsynth with msconvert (#5895, step 3). Runs on a computer with Docker and Rust (the owner's Mac).

Usage: python3 tools/rawsynth_msconvert.py [FOLDER] [--image IMAGE] [--platform PLATFORM] [--no-docker]
1. `cargo run -p mzlab-rawsynth --example write_set -- FOLDER` writes about ten small .raw files and set.json (invented numbers).
2. `tools/raw_layout_check.py` walks the blocks of each file.
3. msconvert in Docker converts each file to FOLDER/msconvert/NAME.mzML (default settings, zlib); its whole output goes to NAME.log beside it.
   The first run downloads the image, a few GB.
4. `mzlab-cli file convert` writes FOLDER/mzlab/NAME.mzML.
5. `examples/mzml_compare.rs` (levels, precursors, points, m/z, intensity) and `tools/raw_filter_compare.py` (filter strings) compare each pair.
The report goes to FOLDER/report.json and to stdout, one line per file. Exit 0 when msconvert opens every file and every pair agrees, 1 otherwise,
2 when a tool is missing. `--no-docker` reuses the msconvert files already in FOLDER/msconvert.
"""
import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGE = "proteowizard/pwiz-skyline-i-agree-to-the-vendor-licenses"


def run(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    print("$", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def tail(text: str, lines: int = 6) -> str:
    return "\n".join(text.strip().splitlines()[-lines:])


def have_image(image: str, platform: str) -> bool:
    """The image is here, downloaded now (with its progress on the screen) if it was not."""
    if run(["docker", "image", "inspect", image]).returncode == 0:
        return True
    cmd = ["docker", "pull", "--platform", platform, image]
    print("$", " ".join(cmd), file=sys.stderr)
    return subprocess.run(cmd, stdout=sys.stderr).returncode == 0


def msconvert(folder: Path, name: str, image: str, platform: str) -> tuple[bool, str]:
    """One file through msconvert in Docker; (it ended well and an mzML came out, the last lines of its output)."""
    out = folder / "msconvert" / (Path(name).stem + ".mzML")
    out.unlink(missing_ok=True)
    cmd = ["docker", "run", "--rm", "--platform", platform, "-e", "WINEDEBUG=-all", "-v", f"{folder}:/data", image,
           "wine", "msconvert", f"/data/{name}", "--mzML", "--zlib", "-o", "/data/msconvert"]
    p = run(cmd)
    out.parent.mkdir(exist_ok=True)
    out.with_suffix(".log").write_text(p.stdout + p.stderr)
    return p.returncode == 0 and out.is_file(), tail(p.stdout + p.stderr, 12)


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
        if a.no_docker:
            row["msconvert"] = (folder / "msconvert" / f"{stem}.mzML").is_file()
        else:
            row["msconvert"], row["msconvert_log"] = msconvert(folder, name, a.image, a.platform)
        ours, theirs = folder / "mzlab" / f"{stem}.mzML", folder / "msconvert" / f"{stem}.mzML"
        row["mzlab"] = ours.is_file()
        if row["msconvert"] and row["mzlab"]:
            c = run([*cargo, "-p", "mzlab-core", "--example", "mzml_compare", "--", str(theirs), str(ours), "--f32"])
            row["compare_exit"], row["compare"] = c.returncode, tail(c.stdout + c.stderr, 30)
            fc = run([sys.executable, str(ROOT / "tools" / "raw_filter_compare.py"), str(ours), str(theirs), "--json"])
            row["filters_exit"], row["filters"] = fc.returncode, fc.stdout.strip()
        ok = row["layout"] and row["msconvert"] and row["mzlab"] and row.get("compare_exit") == 0 and row.get("filters_exit") == 0
        bad += not ok
        report.append(row)
        print(f"{'ok ' if ok else 'BAD'} {name}: layout={'yes' if row['layout'] else 'no'} msconvert={'yes' if row['msconvert'] else 'no'} "
              f"compare={row.get('compare_exit', '-')} filters={row.get('filters_exit', '-')}")
        if not row["msconvert"] and row.get("msconvert_log"):
            print("    " + row["msconvert_log"].replace("\n", "\n    "))
    (folder / "report.json").write_text(json.dumps(report, indent=1) + "\n")
    print(f"report: {folder / 'report.json'}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
