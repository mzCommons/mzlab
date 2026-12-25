"""tools/wasm_lanes.py and `wasm_lanes` (tools/wasm_paralleli.sh): every module of a part is built once, a red lane makes the build fail."""
import os
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import moduli  # noqa: E402
import wasm_lanes  # noqa: E402


@pytest.mark.parametrize("part", list(wasm_lanes.LANES))
def test_every_module_is_in_one_lane(part):
    names = [n for n, r in moduli.load_manifests().items() if r["parte"] == part]
    built = [n for lane in wasm_lanes.lanes(part, names) for n in lane]
    assert sorted(built) == sorted(names)
    listed = " ".join(wasm_lanes.LANES[part]).split()
    assert len(listed) == len(set(listed)) and set(listed) <= set(names), "a lane lists a module twice, or one that is gone"


def test_a_module_no_lane_lists_is_built_in_the_last_one():
    names = ["hr", "brand-new", "pack"]
    assert wasm_lanes.lanes("b", names) == [["hr"], ["pack", "brand-new"]]


def test_the_lanes_cover_the_parts_with_many_modules():
    assert set(wasm_lanes.LANES) == set(moduli.PARTI) - {"core"}


def run(tmp_path, cargo, lanes="4"):
    """`wasm_lanes b` in a folder with a false cargo, wasm-bindgen and wasm-opt: (exit code, output, folder)."""
    tools = tmp_path / "tools"
    tools.mkdir()
    for f in ("wasm_paralleli.sh", "wasm_lanes.py", "moduli.py"):
        (tools / f).write_text((ROOT / "tools" / f).read_text(encoding="utf-8"), encoding="utf-8")
    (tools / "moduli").symlink_to(ROOT / "tools" / "moduli")
    bindir = tmp_path / "bin"
    bindir.mkdir()
    fake = {tools / "cargo_wasm.sh": cargo, tools / "wasm_opt.sh": 'echo "$3 packed"',
            bindir / "wasm-bindgen": 'while [ "$1" != --out-dir ]; do shift; done; mkdir -p "$2"; cp "$3" "$2/$(basename "$3" .wasm)_bg.wasm"'}
    for path, body in fake.items():
        path.write_text(f"#!/usr/bin/env bash\nset -eu\n{body}\n", encoding="utf-8")
        path.chmod(0o755)
    env = {**os.environ, "PATH": f"{bindir}{os.pathsep}{os.environ['PATH']}", "MZLAB_WASM_LANES": lanes}
    r = subprocess.run(["bash", "-c", "set -eu; . tools/wasm_paralleli.sh; wasm_lanes b out; echo END"], cwd=tmp_path, env=env, capture_output=True, text=True, timeout=120)
    return r.returncode, r.stdout + r.stderr, tmp_path


# writes a file that says which package was built, in the target directory of the lane
CARGO = '''pkg=""; for a in "$@"; do [ "${prev:-}" = -p ] && pkg=$a; prev=$a; done
d=$CARGO_TARGET_DIR/wasm32-unknown-unknown/release; mkdir -p "$d"; echo "$*" > "$d/${pkg//-/_}.wasm"'''


@pytest.mark.skipif(sys.platform == "win32", reason="the site is built on Linux and macOS")
@pytest.mark.parametrize("lanes", ["1", "4"])
def test_every_module_gets_its_own_file(tmp_path, lanes):
    rc, out, d = run(tmp_path, CARGO, lanes)
    assert rc == 0 and "END" in out, out
    for n, r in moduli.load_manifests().items():
        if r["parte"] == "b":
            made = list((d / "out" / r["uscita"]).glob("*_bg.wasm"))
            assert len(made) == 1, n
            line = made[0].read_text(encoding="utf-8").split()
            flags = moduli.riga(r).split("|")[2].split()
            assert r["pacchetto"] in line and all(f in line for f in flags), n
            assert f"{n} packed" in out


@pytest.mark.skipif(sys.platform == "win32", reason="the site is built on Linux and macOS")
@pytest.mark.parametrize("where", ["cargo", "wasm-opt"])
def test_a_red_module_makes_the_build_fail(tmp_path, where):
    if where == "cargo":
        rc, out, _ = run(tmp_path, 'case "$*" in *mzlab-mol-wasm*) echo broken crate >&2; exit 101;; esac\n' + CARGO)
        assert "broken crate" in out
    else:
        # the file of the module is missing: the packing in the background fails
        rc, out, _ = run(tmp_path, CARGO + '\ncase "$*" in *mzlab-mol-wasm*) printf "" > "$d/mzlab_mol_wasm.wasm"; chmod 000 "$d/mzlab_mol_wasm.wasm"; mv "$d/mzlab_mol_wasm.wasm" "$d/x";; esac')
    assert rc != 0 and "END" not in out, out
    assert "::error::lane 2 of part b" in out
