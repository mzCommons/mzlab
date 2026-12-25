"""Slow test files that the 3.11 pytest job of a pull request with a Rust change leaves to main, where the `solo311` shard of test.yml runs them on every push.
`python3 tools/ci_pytest_doppi.py <base sha>` writes `ignore=--ignore=tests/a.py ...` (empty when the files must run here) to $GITHUB_OUTPUT.
A Rust change is a diff that matches the Rust filter of rust.yml (tools/ci_inputs.py, the tool its `changes` job calls). No base or a git failure keeps every test.
A pull request that touches a crate of a .wasm keeps the test of that .wasm (`KEPT`): the native engine and the page would else part without a red check."""
import os
import re
import subprocess
import sys
from pathlib import Path

import ci_inputs

ROOT = Path(__file__).resolve().parents[1]
MAIN_ONLY = ["tests/test_guardie_memoria.py", "tests/test_feat_wasm.py", "tests/test_flow_determinismo.py"]
# nothing else runs these files on a pull request: the memory peaks and the determinism are seen on main (owner's choice: 2 red runs alone in 883 over three weeks); a result that
# differs between the .wasm and the engine is not left for later: test file -> the packages it builds
KEPT = {"tests/test_feat_wasm.py": ("mzlab-feat-wasm",)}


def rust_gira(files: list[str]) -> bool:
    """Does the diff run rust.yml? The same rule as its `changes` job: tools/ci_inputs.py (crates, toolchain, embedded and read files)."""
    return ci_inputs.rust_flags(files)["rust"] == "true"


def to_skip(files: list[str]) -> list[str]:
    if not rust_gira(files):
        return []
    return [t for t in MAIN_ONLY if not (t in KEPT and ci_inputs.reaches(files, KEPT[t], t))]


def main(argv: list[str]) -> int:
    skip: list[str] = []
    try:
        if argv and argv[0] and not re.fullmatch(r"0+", argv[0]):
            out = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", argv[0], "HEAD"], check=True, capture_output=True, encoding="utf-8").stdout
            files = [f for f in out.split("\0") if f]
            skip = to_skip(files)
    except (subprocess.CalledProcessError, OSError):
        skip = []
    line = "ignore=" + " ".join(f"--ignore={f}" for f in skip)
    print(line)
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(line + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
