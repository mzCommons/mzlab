"""Every module and file that the page code asks for by name is in the built site.
A name that does not exist fails only when a user gets there: the row of the feature table under the 2D map asked a pool of workers for a module the pool did not have (#7291).
The `window.*` names have their own check (tests/test_page_script_names.py)."""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import build_site  # noqa: E402
import moduli  # noqa: E402

WORKER = "TP_Mine/files/feat-worker.js"
KEYS = {key for row in moduli.load_manifests().values() for key in row.get("chiavi", {})}


def scripts():
    names = subprocess.run(["git", "ls-files", "mzlab/web/*.js", "flow/*.js", "TP_Mine/*.js"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
    return {n: (ROOT / n).read_text(encoding="utf-8") for n in names if "/vendor/" not in n}


SCRIPTS = scripts()


def needs():
    """method of the pool -> the modules it loads, as feat-worker.js writes them"""
    pool, out = SCRIPTS[WORKER], {}
    names = list(re.finditer(r"(?m)^    (?:async )?(\w+)\(.*\{$|(?:^    |[{,] )(\w+): (?:async )?(?:\w+|\([^=]*\)) => |^    (?:async )?(\w+)\(.*\{ return submit", pool))
    for at, after in zip(names, [*names[1:], None]):
        found = set(re.findall(r'\bload\("(\w+)"\)', pool[at.start():after.start() if after else len(pool)]))
        if found: out[at[1] or at[2] or at[3]] = found
    return out


def test_modules_of_the_manifest():
    wrong, seen = [], set()
    for name, text in SCRIPTS.items():
        asked = re.findall(r"\bw\(man\.(\w+)\)", text) if "wasm-feat" in text else []
        asked += re.findall(r'\bload\("(\w+)"\)', text) if name == WORKER or "worker-flow-wasm.js" in text else []
        seen.update(asked)
        wrong += [f"{name}: {key}" for key in asked if key not in KEYS]
    assert not wrong, f"not a module of tools/moduli: {wrong}"
    assert {"table", "untargeted", "flowpkg"} <= seen, "the names are read from the scripts"


def test_files_of_mzfinder(tmp_path):
    build_site.pack_mzfinder(tmp_path)
    asked = {(name, path) for name, text in SCRIPTS.items() for path in re.findall(r"""["'`](mzfinder/[\w./-]+\.\w+)["'`]""", text)}
    assert len(asked) > 10
    assert not [a for a in asked if not (tmp_path / a[1]).is_file()]


def test_the_pool_of_attributio_has_what_its_callers_use():
    # this pool is made with the modules of the campaigns only; a session or a view that needs others takes the pool of the runner
    made = SCRIPTS["TP_Mine/js/50_attributio.js"]
    has = set(re.findall(r"[{ (](\w+): \{ jsUrl", made)); assert {"feat", "attributio"} <= has, has
    methods = needs(); assert methods["rowTraces"] == {"table"} and methods["formulaId"] == {"untargeted"}, methods
    wrong = []
    for name, text in SCRIPTS.items():
        for line in text.splitlines():
            if "ATTRIBUTIO_CORE.pool" not in line or "MZLAB_DESKTOP" in line: continue      # the app has its own pool, with every route
            if re.search(r"ATTRIBUTIO_CORE\.pool\b(?!\()", line) and not re.search(r"ATTRIBUTIO_\w+\.(?:mount|open)\(", line): wrong.append(f"{name}: the pool goes to a caller outside the campaigns")
            used = re.findall(r"ATTRIBUTIO_CORE\.pool\(\)\)\.(\w+)\(", line) + (re.findall(r"\bpool\.(\w+)\(", line) if "ATTRIBUTIO_CORE.pool()," in line else [])
            wrong += [f"{name}: {m} needs {sorted(methods[m] - has)}" for m in used if m in methods and methods[m] - has]
    assert not wrong, wrong
