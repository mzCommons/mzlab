"""The command line on paths that only Windows gets wrong: accents and spaces, more than 260 characters, a UNC share and the reserved device names.
`features` reads one synthetic example and writes its table in each place; every table must be the bytes of the one made in a plain folder.
Used by desktop.yml on the built Windows app (night and by hand). Standard library only; off Windows the share case is skipped.
Usage: python3 tools/windows_paths_check.py PROGRAM [PREFIX_ARGS...]   (e.g. `target/desktop/mzlab.exe cli`). Exit 0 ok, 1 a case failed."""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

EXAMPLE = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "esempi" / "HRMS-0min.mzML"
ODD = "prova àè ü µ 中 (copy) & co"


def long_path(path):
    r"""`path` as this script itself can open it past 260 characters (the program gets the plain form)."""
    return "\\\\?\\" + os.path.abspath(path) if os.name == "nt" else str(path)


def features(prefix, source, out, cwd):
    """Runs `features SOURCE --out OUT`: (exit code, stderr)."""
    run = subprocess.run([*prefix, "features", str(source), "--out", str(out)], cwd=cwd, capture_output=True, timeout=60)
    return run.returncode, run.stderr.decode("utf-8", "replace").strip()[-600:]


def table(path):
    try:
        with open(long_path(path), "rb") as f:
            return f.read()
    except OSError:
        return None


def check(prefix, root):
    """The problems found, empty when every case passes."""
    root, problems = Path(root), []

    def place(folder):
        os.makedirs(long_path(folder), exist_ok=True)
        shutil.copyfile(EXAMPLE, long_path(folder / EXAMPLE.name))
        return folder

    plain = place(root / "plain")
    code, err = features(prefix, plain / EXAMPLE.name, plain / "t.csv", root)
    wanted = table(plain / "t.csv")
    if code or not wanted:
        return [f"plain folder: exit {code}: {err}"]

    def same(case, source, out, cwd, made):
        code, err = features(prefix, source, out, cwd)
        if code:
            problems.append(f"{case}: exit {code}: {err}")
        elif table(made) != wanted:
            problems.append(f"{case}: exit 0 but the table is missing or differs")

    odd = place(root / ODD)
    same("accents and spaces", odd / EXAMPLE.name, odd / "tabella è 中.csv", root, odd / "tabella è 中.csv")

    deep = root
    while len(str(deep)) < 280:
        deep = deep / ("folder " + "x" * 30)
    place(deep)
    same("over 260 characters, full paths", deep / EXAMPLE.name, deep / "t.csv", root, deep / "t.csv")
    rel = deep.relative_to(root)
    same("over 260 characters, relative paths", rel / EXAMPLE.name, rel / "r.csv", root, deep / "r.csv")

    if os.name == "nt":
        drive, rest = os.path.splitdrive(str(odd))
        share = Path(f"\\\\localhost\\{drive[0]}${rest}")
        same("UNC share", share / EXAMPLE.name, share / "unc.csv", root, odd / "unc.csv")

    # A reserved device name: a file or a refusal, never "done" with nothing written.
    for name in ("CON.csv", "NUL.csv", "aux.csv", "COM1.csv"):
        code, err = features(prefix, plain / EXAMPLE.name, plain / name, root)
        there = name in os.listdir(plain)
        if code == 0 and not there:
            problems.append(f"reserved name {name}: exit 0 but no file is there")
        elif code not in (0, 6):
            problems.append(f"reserved name {name}: exit {code}: {err}")
    return problems


def main(argv):
    if not argv:
        print(__doc__, file=sys.stderr)
        return 1
    prefix = [str(Path(argv[0]).resolve()), *argv[1:]]
    root = tempfile.mkdtemp(prefix="mzlab-paths-")
    try:
        problems = check(prefix, root)
    finally:
        shutil.rmtree(long_path(root), ignore_errors=True)  # long and reserved names are removed only in the \\?\\ form
    for p in problems:
        print(p, file=sys.stderr)
    print("paths: ok" if not problems else f"paths: {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
