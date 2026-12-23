"""The pipeline of mzFinder in WebAssembly (crates/mzlab-feat-wasm) gives the same bytes as the native engine: the `.mzfeatf` of every file, the `.mzfeat` of the
series and the one with the graph of the proofs have the same SHA-256 whether the example `native` or the `.wasm` (through Node) makes them. The series is the
synthetic one of tools/feat_mirato.py (profile `piccolo`; the tests of the `Spill` of the page use the profile `debole`). Skipped without cargo, the wasm32 target, wasm-bindgen, node or numpy, except in CI (`CI` set), where a missing tool is a failure: the parity of the site and the app must not pass by not running."""
import json
import os
import re
import struct
import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from cargo_util import build, cli, wasm_leg, wasm_module

ROOT = Path(__file__).resolve().parents[1]
pytestmark, test_the_tools_are_there_in_ci = wasm_leg()
PARENT = ["--parent", "C21H32N2O2", "--rules", str(ROOT / "TP_Mine/data/regole_tp_3.json"), "--parent-mz", "345.253655", "--parent-rt", "1.0"]


def run(*a):
    return subprocess.run(a, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


@pytest.fixture(scope="module")
def built(tmp_path_factory):
    """The synthetic series, the native example and the .wasm (nodejs target), built once."""
    if os.environ.get("CI"):
        import numpy  # noqa: F401  (a missing numpy fails in CI instead of skipping the parity)
    else:
        pytest.importorskip("numpy")
    root = tmp_path_factory.mktemp("feat")
    ser = root / "ser"
    # the series (python) is independent of the two builds (cargo takes the lock of the target folder one after the other): they run at the same time
    with ThreadPoolExecutor(2) as pool:
        made = pool.submit(run, "python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(ser))
        build("-p", "mzlab-feat-wasm", "--example", "native", runner=run)
        module = wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", runner=run)
        made.result()
    idx = sorted(str(p) for p in ser.glob("*.mzidx"))
    assert len(idx) == 6
    pkg = root / "pkg"
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(module))
    return root, idx, pkg


def native(root, idx, name, *extra):
    out = root / name
    out.mkdir(exist_ok=True)
    got = run("target/release/examples/native", str(out), *idx, *PARENT, *extra)
    return got, out


def wasm(root, idx, pkg, name, *extra):
    out = root / name
    out.mkdir(exist_ok=True)
    return run("node", str(ROOT / "tests" / "feat_wasm_node.js"), str(pkg), str(out), *idx, *PARENT, *extra), out


def test_wasm_and_native_give_the_same_mzfeat_bytes(built):
    root, idx, pkg = built
    nat, nat_dir = native(root, idx, "nat")
    got, wasm_dir = wasm(root, idx, pkg, "wasm")
    assert got == nat
    assert "series_evid.mzfeat" in got and "hypotheses" in got
    for f in sorted(p.name for p in nat_dir.iterdir()):
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f


ADAP = '{"fill": true, "layers": [{"step": "features.detect", "params": {"algorithm": "adap_localmin", "floor": 10000, "min_height": 30000, "smooth_window": 5, "noise_factor": 1.5}}]}'


def test_the_adap_localmin_detection_gives_the_same_bytes_native_and_in_node(built):
    """The algorithm `adap_localmin` of the Flow step `features.detect` (layers of a Flow run) writes the same `.mzfeatf` of every file and the same
    `series.mzfeat` in the .wasm as natively, and not those of the default `masstrace`. `series_evid.mzfeat` is left out: the proofs entries of the
    .wasm read the recipe without its layers (`recipe_from_json`), so a layered recipe gives other proofs there whatever the algorithm."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_adap", "--recipe", ADAP)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_adap", "--recipe", ADAP)
    _, mt_dir = native(root, idx, "nat_mt", "--recipe", '{"fill": true, "layers": []}')
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    assert (nat_dir / "series.mzfeat").read_bytes() != (mt_dir / "series.mzfeat").read_bytes(), "adap_localmin and masstrace give the same table: the test proves nothing"


JOIN = '{"fill": true, "layers": [{"step": "features.align", "params": {"algorithm": "join"}}, {"step": "features.gapfill", "params": {"algorithm": "peak_finder"}}]}'


def test_the_join_aligner_and_the_peak_finder_give_the_same_bytes_native_and_in_node(built):
    """The algorithms `join` of `features.align` and `peak_finder` of `features.gapfill` write the same files in the .wasm as natively, and not the
    table of the defaults `groups` and `integrate`. `series_evid.mzfeat` is left out for the reason given in the test above."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_join", "--recipe", JOIN)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_join", "--recipe", JOIN)
    _, def_dir = native(root, idx, "nat_groups", "--recipe", '{"fill": true, "layers": []}')
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    assert (nat_dir / "series.mzfeat").read_bytes() != (def_dir / "series.mzfeat").read_bytes(), "join and groups give the same table: the test proves nothing"



GROUPER = '{"fill": true, "layers": [{"step": "features.detect", "params": {"isotopes": "grouper", "iso_rt_tol": 0.1, "iso_representative": "lowest_mz"}}]}'


def test_the_isotope_grouper_gives_the_same_bytes_native_and_in_node(built):
    """The isotope grouping `grouper` of `features.detect` (the isotope grouper of mzmine) writes the same `.mzfeatf` of every file and the same
    `series.mzfeat` in the .wasm as natively, and not the files of the default `averagine`. `series_evid.mzfeat` is left out for the reason given
    in the test of `adap_localmin`."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_grouper", "--recipe", GROUPER)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_grouper", "--recipe", GROUPER)
    _, def_dir = native(root, idx, "nat_averagine", "--recipe", '{"fill": true, "layers": []}')
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    feats = [f for f in names if f.endswith(".mzfeatf")]
    assert feats and any((nat_dir / f).read_bytes() != (def_dir / f).read_bytes() for f in feats), "grouper and averagine give the same files: the test proves nothing"

FINDER = '{"fill": true, "layers": [{"step": "features.detect", "params": {"isotopes": "finder", "finder_auto": false}}]}'


def test_the_isotope_finder_gives_the_same_bytes_native_and_in_node(built):
    """The isotope grouping `finder` of `features.detect` (the isotope finder of mzmine, on the apex spectrum of each feature) writes the same
    `.mzfeatf` of every file and the same `series.mzfeat` in the .wasm as natively, and not the files of the default `averagine`.
    `series_evid.mzfeat` is left out for the reason given in the test of `adap_localmin`."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_finder", "--recipe", FINDER)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_finder", "--recipe", FINDER)
    _, def_dir = native(root, idx, "nat_averagine_f", "--recipe", '{"fill": true, "layers": []}')
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    feats = [f for f in names if f.endswith(".mzfeatf")]
    assert feats and any((nat_dir / f).read_bytes() != (def_dir / f).read_bytes() for f in feats), "finder and averagine give the same files: the test proves nothing"


WINDOW = '{"fill": true, "layers": [{"step": "features.detect", "params": {"area_base": "zero", "area_from": "window"}}]}'
XIC = '{"fill": true, "layers": [{"step": "features.detect", "params": {"area_base": "zero", "area_from": "xic"}}]}'
CHANNEL = '{"fill": true, "layers": [{"step": "features.detect", "params": {"area_base": "zero", "area_from": "channel"}}]}'
FOOT = '{"fill": true, "layers": [{"step": "features.detect", "params": {"area_base": "foot"}}]}'


def test_the_area_from_the_foot_gives_the_same_bytes_native_and_in_node(built):
    """`area_base` = `foot` of `features.detect` (the area above the background beside each peak, detected or filled) is the default and writes the
    same files in the .wasm as natively, and not the files of `zero`. `series_evid.mzfeat` is left out as above."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_foot", "--recipe", FOOT)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_foot", "--recipe", FOOT)
    _, def_dir = native(root, idx, "nat_foot_default", "--recipe", '{"fill": true, "layers": []}')
    _, zero_dir = native(root, idx, "nat_foot_zero", "--recipe", XIC)
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes() == (def_dir / f).read_bytes(), f
        assert (nat_dir / f).read_bytes() != (zero_dir / f).read_bytes(), f"foot and zero give the same {f}: the test proves nothing"


def test_the_channel_area_gives_the_same_bytes_native_and_in_node(built):
    """`area_from` = `channel` of `features.detect` (the area of the points of the trace that found the row) writes the same `.mzfeatf` of every
    file and the same `series.mzfeat` in the .wasm as natively, and not the files of `xic` (the trapezoid of the quality trace on the real retention times).
    `series_evid.mzfeat` is left out as above."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_channel", "--recipe", CHANNEL)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_channel", "--recipe", CHANNEL)
    _, xic_dir = native(root, idx, "nat_xic_explicit", "--recipe", XIC)
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    feats = [f for f in names if f.endswith(".mzfeatf")]
    assert feats and any((nat_dir / f).read_bytes() != (xic_dir / f).read_bytes() for f in feats), "channel and xic give the same files: the test proves nothing"




def test_the_xic_area_gives_the_same_bytes_native_and_in_node(built):
    """`area_from` = `xic` (the trapezoid of the quality trace on the real retention times) writes the same files in the .wasm as natively, and
    not the files of `window`. `series_evid.mzfeat` is left out as above."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_xic", "--recipe", XIC)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_xic", "--recipe", XIC)
    _, win_dir = native(root, idx, "nat_xic_window", "--recipe", WINDOW)
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    feats = [f for f in names if f.endswith(".mzfeatf")]
    assert feats and any((nat_dir / f).read_bytes() != (win_dir / f).read_bytes() for f in feats), "xic and window give the same files: the test proves nothing"


WIDE = '{"fill": true, "layers": [{"step": "features.detect", "params": {"stitch": "wide"}}]}'
STRICT = '{"fill": true, "layers": [{"step": "features.detect", "params": {"stitch": "strict"}}]}'


def test_the_strict_stitch_gives_the_same_bytes_native_and_in_node(built):
    """`stitch` = `strict` of `features.detect` (only overlapping pieces, or touching ones above 2e6) writes the same files in the .wasm as natively,
    and not the files of the default `wide` (touching pieces joined at any height), which are those of the explicit `wide`. `series_evid.mzfeat` is left out as above."""
    root, idx, pkg = built
    _, nat_dir = native(root, idx, "nat_strict", "--recipe", STRICT)
    _, wasm_dir = wasm(root, idx, pkg, "wasm_strict", "--recipe", STRICT)
    _, def_dir = native(root, idx, "nat_wide", "--recipe", '{"fill": true, "layers": []}')
    _, wide_dir = native(root, idx, "nat_wide_explicit", "--recipe", WIDE)
    assert all((def_dir / p.name).read_bytes() == p.read_bytes() for p in wide_dir.iterdir() if p.name != "series_evid.mzfeat"), "wide is the default"
    names = sorted(p.name for p in nat_dir.iterdir() if p.name != "series_evid.mzfeat")
    assert "series.mzfeat" in names and len(names) > 1
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    feats = [f for f in names if f.endswith(".mzfeatf")]
    assert feats and any((nat_dir / f).read_bytes() != (def_dir / f).read_bytes() for f in feats), "strict and wide give the same files: the test proves nothing"

@pytest.mark.parametrize("mode", ["ion", "family"])
def test_a_reduced_budget_gives_the_same_sha256_native_and_in_node(built, mode):
    """The contract of memory: the `.mzfeatf`, the `.mzfeat` and the one with `evid` have the same SHA-256 in memory and under a budget (slabs of m/z,
    graph made identity by identity), natively and in the .wasm. Per family too (the groups of ions made slab by slab, the votes read a file at a time)."""
    root, idx, pkg = built
    recipe = ("--recipe", '{"mode":"%s"}' % mode)
    ref, _ = native(root, idx, f"ref-{mode}", *recipe)
    for mb in (192, 3, 1.5) if mode == "family" else (192, 1, 0.5):
        nat, _ = native(root, idx, f"nat-{mode}-{mb}", *recipe, "--budget-mb", str(mb))
        assert nat == ref, f"native, {mb} MB"
        got, _ = wasm(root, idx, pkg, f"wasm-{mode}-{mb}", *recipe, "--budget-mb", str(mb))
        assert got == ref, f"wasm, {mb} MB"


def test_the_alignment_tells_the_page_the_same_steps_native_and_in_node(built):
    """The progress of `align_series_to` (slabs and files of gap filling, at most once per 1 %) ends where the native one ends, with the same bytes."""
    root, idx, pkg = built
    args = (*idx, *PARENT, "--recipe", '{"mode":"family"}', "--budget-mb", "1.5")
    got = []
    for name, cmd in (("nat-steps", ["target/release/examples/native"]), ("wasm-steps", ["node", str(ROOT / "tests" / "feat_wasm_node.js"), str(pkg)])):
        (root / name).mkdir(exist_ok=True)
        p = subprocess.run([*cmd, str(root / name), *args], cwd=ROOT, capture_output=True, encoding="utf-8")
        assert p.returncode == 0, p.stderr
        steps, done, total = map(int, re.search(r"align steps (\d+) last (\d+) of (\d+)", p.stderr).groups())
        got.append((p.stdout, steps, done, total))
    assert got[0] == got[1]
    _, steps, done, total = got[0]
    assert total > 1 and done == total and 1 < steps <= 102, got[0][1:]

@pytest.fixture(scope="module")
def weak(built):
    """The series `debole` (tools/feat_mirato.py: `piccolo` plus thousands of weak features in every file) and the bytes of the native engine in memory."""
    root, _, _ = built
    ser = root / "ser-debole"
    run("python3", "tools/feat_mirato.py", "--seed", "2", "--profile", "debole", "--out", str(ser))
    idx = sorted(str(p) for p in ser.glob("*.mzidx"))
    assert len(idx) == 6
    ref, _ = native(root, idx, "ref-debole", "--recipe", '{"mode":"family"}')
    return idx, ref


def spilling(built, idx, name, mb, spill, *extra):
    root, _, pkg = built
    out = root / name
    out.mkdir(exist_ok=True)
    args = ["--budget-mb", str(mb)] + (["--spill", spill] if spill else []) + list(extra)
    return subprocess.run(["node", str(ROOT / "tests" / "feat_wasm_node.js"), str(pkg), str(out), *idx, *PARENT, "--recipe", '{"mode":"family"}', *args],
                          cwd=ROOT, capture_output=True, encoding="utf-8")


@pytest.mark.parametrize("mb", [1.5, 0.5])
def test_the_weak_tables_in_a_spill_of_the_page_give_the_same_sha256(built, weak, mb):
    """The optional `spill` of `align_series_to` (an object of the page with `put` and `get`) changes where the weak tables wait, not the bytes: with the
    series `debole` the weak tables do not fit in half of what is free, so each of the 6 files goes to `put` and every slab reads all the files with `get`."""
    idx, ref = weak
    p = spilling(built, idx, f"spill-{mb}", mb, "1")
    assert p.returncode == 0, p.stderr
    assert p.stdout == ref, f"{mb} MB"
    puts, gets = map(int, re.search(r"spill puts (\d+) gets (\d+)", p.stderr).groups())
    assert puts == len(idx)
    assert gets >= 2 * len(idx) and gets % len(idx) == 0       # more than one slab, each reading every file


@pytest.mark.parametrize("mb,spill", [(192, None), (1.5, "1")])
def test_the_weak_candidates_of_the_detection_give_the_same_sha256_with_fewer_reads(built, weak, mb, spill):
    """The weak candidates the worker keeps from each detection (`detect_weak_file_to`, as the app keeps its `.weak` files), handed to `align_series_to`,
    give the bytes of the alignment that detects every file again, in memory and with the weak tables in a spill; the alignment then reads the indexes less."""
    idx, ref = weak
    again = spilling(built, idx, f"again-{mb}", mb, spill)
    p = spilling(built, idx, f"kept-{mb}", mb, spill, "--weak", "1")
    assert again.returncode == 0 and p.returncode == 0, p.stderr
    assert p.stdout == ref == again.stdout, f"{mb} MB"
    reads = [int(re.search(r"align reads (\d+)", q.stderr).group(1)) for q in (p, again)]
    assert reads[0] < reads[1], reads


def test_a_budget_where_the_weak_tables_do_not_fit_is_refused_without_a_spill(built, weak):
    idx, _ = weak
    p = spilling(built, idx, "no-spill", 1.5, None)
    assert p.returncode != 0
    assert '"error_key":"error.memoryBudget"' in p.stderr and '"fase":"align"' in p.stderr


def test_a_get_that_throws_is_a_refusal_with_the_key_and_not_a_panic(built, weak):
    idx, _ = weak
    p = spilling(built, idx, "get-fails", 1.5, "fail")
    assert p.returncode != 0
    assert '"error_key":"error.memoryBudget"' in p.stderr and '"fase":"align"' in p.stderr
    assert "panick" not in p.stderr and "unreachable" not in p.stderr


def test_a_budget_that_fits_nothing_is_refused_with_the_key_and_the_files_saved(built):
    root, idx, pkg = built
    out = root / "refused"
    out.mkdir(exist_ok=True)
    p = subprocess.run(["node", str(ROOT / "tests" / "feat_wasm_node.js"), str(pkg), str(out), *idx, "--recipe", '{"mode":"ion"}', "--budget-mb", "0.05"],
                       cwd=ROOT, capture_output=True, encoding="utf-8")
    assert p.returncode != 0
    assert "error.memoryBudget" in p.stderr and "align" in p.stderr
    # the phase before is already saved
    assert len(list(out.glob("*.mzfeatf"))) == len(idx) and not (out / "series_evid.mzfeat").exists()


@pytest.fixture(scope="module")
def built_sizes(built, tmp_path_factory):
    """The same series with a .wasm that also carries `untargeted` (default features + untargeted)."""
    root, idx, _ = built
    pkg = tmp_path_factory.mktemp("pkg_sizes")
    run("wasm-bindgen", "--target", "nodejs", "--no-typescript", "--out-dir", str(pkg), str(wasm_module("--target", "wasm32-unknown-unknown", "-p", "mzlab-feat-wasm", "--features", "untargeted", runner=run)))
    return idx, pkg


def test_fewer_sizes_than_files_is_an_error_and_not_a_trap(built_sizes):
    idx, pkg = built_sizes
    out = run("node", str(ROOT / "tests" / "feat_wasm_sizes_node.js"), str(pkg), str(ROOT / "TP_Mine/data/regole_tp_3.json"), *idx)
    assert out.splitlines() == ["ok align_untargeted_to", "ok align_untargeted_to afterwards", "ok build_evidence_to", "ok build_evidence_to afterwards"], out


@pytest.fixture(scope="module")
def lr_drift(built):
    """The 8-sample unit-resolution drift series of tools/lr_synthetic.py (profile and centroid mzML), indexed by the CLI: the paths of the `.mzidx` of each."""
    root, _, _ = built
    cache, out = root / "lr_cache", {}
    for mode in ("profile", "centroid"):
        d = root / f"lr_{mode}"
        run("python3", "tools/lr_synthetic.py", str(d), "--drift-series", mode)
        files = sorted(str(p) for p in d.glob("drift-s*.mzML"))
        listed = json.loads(cli("file", "index", "--cache", str(cache), *files).stdout)["files"]
        out[mode] = [str(cache / f["key"]) for f in listed]
        assert len(out[mode]) == 8
    return out


OFF = '{"centroid": "off", "recenter": "off", "dedup": "off"}'


def plain(root, idx, pkg, name, recipe, *extra, pin=False):
    """The native example and the .wasm on `idx` with no hypotheses: (native dir, wasm dir), the printed SHA-256 lines already compared. `pin` gives the floor
    and the minimum height of the unit profile as the user's own values (they win over the measured ones), for the tests of rows the measured height drops."""
    recipe = json.dumps({**json.loads(recipe or "{}"), "floor": 3000, "min_height": 7000}) if pin else recipe
    nat_dir, wasm_dir = root / f"{name}_nat", root / f"{name}_wasm"
    nat_dir.mkdir(exist_ok=True)
    wasm_dir.mkdir(exist_ok=True)
    nat = run("target/release/examples/native", str(nat_dir), *idx, "--recipe", recipe, *extra)
    got = run("node", str(ROOT / "tests" / "feat_wasm_node.js"), str(pkg), str(wasm_dir), *idx, "--recipe", recipe, *extra)
    assert got == nat
    return nat_dir, wasm_dir


@pytest.mark.parametrize("mode", ["profile", "centroid"])
@pytest.mark.parametrize("recipe,tag", [("", "auto"), (OFF, "off")])
def test_the_unit_resolution_screen_gives_the_same_bytes_native_and_in_node(built, lr_drift, mode, recipe, tag):
    """`centroid`, `recenter` and `dedup` (unit resolution: profile scans centroided before detection, the m/z drift of each file measured and removed,
    the duplicate rows merged) act in the .wasm as natively: every `.mzfeatf` and the `series.mzfeat` have the same bytes, with the defaults and with the three switches off."""
    root, _, pkg = built
    nat_dir, wasm_dir = plain(root, lr_drift[mode], pkg, f"lr_{mode}_{tag}", recipe)
    names = sorted(p.name for p in nat_dir.iterdir())
    assert "series.mzfeat" in names and len(names) == 9
    for f in names:
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f


def test_the_unit_resolution_switches_reach_the_node_module(built, lr_drift):
    """On the profile series the defaults and the switches off write other tables in the .wasm too (the test above would pass on two modules that both
    ignored the keys), and a centroid series has the file bytes it had before the switches."""
    root, _, pkg = built
    auto, _ = plain(root, lr_drift["profile"], pkg, "lr_sw_auto", "")
    off, _ = plain(root, lr_drift["profile"], pkg, "lr_sw_off", OFF)
    assert (auto / "series.mzfeat").read_bytes() != (off / "series.mzfeat").read_bytes()
    c_auto, _ = plain(root, lr_drift["centroid"], pkg, "lr_c_auto", "")
    c_off, _ = plain(root, lr_drift["centroid"], pkg, "lr_c_off", '{"centroid": "off"}')
    for f in sorted(p.name for p in c_auto.iterdir() if p.suffix == ".mzfeatf"):
        assert (c_auto / f).read_bytes() == (c_off / f).read_bytes(), f


@pytest.fixture(scope="module")
def lr_offsets(built):
    """The 5-sample series of tools/lr_synthetic.py with the instrument offsets +0.24 +- 0.05 Da (centroid mzML), indexed by the CLI."""
    root, _, _ = built
    d = root / "lr_offsets"
    run("python3", "tools/lr_synthetic.py", str(d), "--offset-series", "centroid")
    files = sorted(str(p) for p in d.glob("offs-s*.mzML"))
    listed = json.loads(cli("file", "index", "--cache", str(root / "lr_cache"), *files).stdout)["files"]
    out = [str(root / "lr_cache" / f["key"]) for f in listed]
    assert len(out) == 5
    return out


@pytest.mark.parametrize("recipe,tag", [('{"mz_offset": "auto:130.2"}', "auto"), ('{"mz_offset": "0.24"}', "fixed"), ('{"mz_offset": "+:auto:130.2,-:0.1"}', "polar")])
def test_the_mz_offset_gives_the_same_bytes_native_and_in_node(built, lr_offsets, recipe, tag):
    """`mz_offset` of `features.align` (a number, or measured per file on a known ion from its index) is applied by the .wasm as natively: every `.mzfeatf`
    and the `series.mzfeat` have the same bytes, and the table differs from the one without it."""
    root, _, pkg = built
    nat_dir, wasm_dir = plain(root, lr_offsets, pkg, f"lr_off_{tag}", recipe)
    for f in sorted(p.name for p in nat_dir.iterdir()):
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    base, _ = plain(root, lr_offsets, pkg, f"lr_off_none_{tag}", "")
    assert (nat_dir / "series.mzfeat").read_bytes() != (base / "series.mzfeat").read_bytes()


@pytest.fixture(scope="module")
def rt_series(built):
    """The 4 centroid samples of tools/lr_synthetic.py whose apexes run later by 0, 0.1, 0.15, 0.15 min, indexed by the CLI, and their internal reference."""
    return rt_files(built[0], "rt_series", "--rt-series", "rts", 0.3)


def rt_files(root, name, flag, prefix, span):
    """The 4 samples that `tools/lr_synthetic.py FLAG` writes, indexed by the CLI, and the `rt_ref` text of their internal reference."""
    d = root / name
    run("python3", "tools/lr_synthetic.py", str(d), flag)
    files = sorted(str(p) for p in d.glob(f"{prefix}-s*.mzML"))
    listed = json.loads(cli("file", "index", "--cache", str(root / "lr_cache"), *files).stdout)["files"]
    out = [str(root / "lr_cache" / f["key"]) for f in listed]
    assert len(out) == 4
    ref = json.loads((d / f"{prefix}-ref.json").read_text())
    return out, f"{ref['mz']}@{ref['rt']}:{span}"


@pytest.mark.parametrize("budget", [(), ("--budget-mb", "0.01")])
def test_the_rt_reference_gives_the_same_bytes_native_and_in_node(built, rt_series, budget):
    """`rt_ref` of `features.align` (each file's RT shifted by the apex of an internal reference ion before the grouping) acts in the .wasm as natively,
    in memory and in slabs (0.01 MB: `flow_budget_tests_rtref.rs` checks the way): the same bytes, the table of the alignment in memory, not the one without it."""
    (root, _, pkg), (idx, spec) = built, rt_series
    nat_dir, wasm_dir = plain(root, idx, pkg, f"rt_ref_on{len(budget)}", json.dumps({"rt_ref": spec}), *budget)
    for f in sorted(p.name for p in nat_dir.iterdir()):
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    base, _ = plain(root, idx, pkg, "rt_ref_off", "")
    memory = plain(root, idx, pkg, "rt_ref_on0", json.dumps({"rt_ref": spec}))[0] / "series.mzfeat"
    assert (base / "series.mzfeat").read_bytes() != (nat_dir / "series.mzfeat").read_bytes() == memory.read_bytes()


@pytest.fixture(scope="module")
def rt_late(built):
    """The 4 centroid samples of tools/lr_synthetic.py --rt-late (the last two 0.55 min late, above the 0.5 min of the RT map; the last ion of the
    last one under the minimum height), indexed by the CLI, and their internal reference."""
    return rt_files(built[0], "rt_late", "--rt-late", "rtl", 0.7)


def test_the_rt_reference_fills_a_late_gap_with_the_same_bytes_native_and_in_node(built, rt_late):
    """With `rt_ref` and a shift above 0.5 min the gap filling looks for a row in each file at the row RT plus that file's shift, and the RT range of a
    row is in the reference frame: the same bytes in the .wasm as natively, the weak ion of the last file filled (one cell, state 2), none without it."""
    root, _, pkg = built
    idx, spec = rt_late
    nat_dir, wasm_dir = plain(root, idx, pkg, "rt_late_on", json.dumps({"rt_ref": spec}), pin=True)
    for f in sorted(p.name for p in nat_dir.iterdir()):
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    assert state_counts(nat_dir / "series.mzfeat").get(2, 0) == 1, state_counts(nat_dir / "series.mzfeat")


@pytest.fixture(scope="module")
def lr_replicates(built):
    """The 4 noise replicates of tools/lr_synthetic.py (a strong ion cut in two rows in some of them), indexed by the CLI."""
    root, _, _ = built
    d = root / "lr_replicates"
    run("python3", "tools/lr_synthetic.py", str(d), "--replicates", "4")
    files = sorted(str(p) for p in d.glob("rep-s*.mzML"))
    listed = json.loads(cli("file", "index", "--cache", str(root / "lr_cache"), *files).stdout)["files"]
    out = [str(root / "lr_cache" / f["key"]) for f in listed]
    assert len(out) == 4
    return out


@pytest.mark.parametrize("recipe,tag", [("", "default"), ('{"dedup_overlap": 0.3}', "loose"), ('{"dedup_overlap": 0}', "off")])
def test_the_dedup_overlap_rule_gives_the_same_bytes_native_and_in_node(built, lr_replicates, recipe, tag):
    """`dedup_overlap` of `features.gapfill` (merge of one peak cut in two rows by their overlap in the files where both were detected, 0 = rule off) acts
    in the .wasm as natively: every `.mzfeatf` and the `series.mzfeat` have the same bytes, and the default table differs from the one without the rule (the
    key reaches the .wasm). The same CLI table is checked by `features_dedup_tests.rs`."""
    root, _, pkg = built
    nat_dir, wasm_dir = plain(root, lr_replicates, pkg, f"lr_dedup_{tag}", recipe, pin=True)
    for f in sorted(p.name for p in nat_dir.iterdir()):
        assert (nat_dir / f).read_bytes() == (wasm_dir / f).read_bytes(), f
    off, _ = plain(root, lr_replicates, pkg, f"lr_dedup_ref_{tag}", '{"dedup_overlap": 0}', pin=True)
    differs = (nat_dir / "series.mzfeat").read_bytes() != (off / "series.mzfeat").read_bytes()
    assert differs == (recipe != '{"dedup_overlap": 0}'), "the overlap rule must change the replicate table, and only when it is on"


def cell_array(path, name, code):
    """An array of `series.mzfeat` (one value per cell) read from its header; `code` is its `struct` type."""
    raw = Path(path).read_bytes()
    assert raw[:8] == b"MZFEAT01"
    head = int.from_bytes(raw[8:16], "little")
    a = next(x for x in json.loads(raw[16:16 + head])["arrays"] if x["name"] == name)
    base = (16 + head + 63) // 64 * 64  # the arrays start after the meta padded to 64 bytes (`store.rs`)
    return struct.unpack_from(f"<{a['count']}{code}", raw, base + a["offset"])


def state_counts(path):
    """Cells of `series.mzfeat` by state (0 detected, 2 filled, 3 absent, ...), so the gap fill is counted."""
    cells = cell_array(path, "state", "B")
    return {s: cells.count(s) for s in sorted(set(cells))}


# 339 until the fill gave each row its own peak (#6553): 232 of those cells held an area already written in other rows of the same file (the whole trace of a
# constant background ion, up to 11 times). 163 until two files kept two compounds 0.13 min apart in one row (#6582). 162 until an ion that
# only elutes with another one kept its own row (#7371). 161 until the rows that noise makes left the table (#7512). The .wasm once filled 58 (a lean index without the scan table).
FILLED_CELLS = 33


def test_the_gap_fill_of_a_centroiding_series_fills_as_many_cells_in_node_as_natively(built, lr_replicates):
    """The browser fill reads the scan table of a series that is centroided (profile scans of a unit-resolution series): with the lean index it filled fewer
    cells than the app. The count of filled cells (state 2) is pinned, and is the same native and in node. No signal is written in two rows: the filled areas
    of a file all differ."""
    root, _, pkg = built
    nat_dir, wasm_dir = plain(root, lr_replicates, pkg, "lr_fill", "", pin=True)
    nat, got = state_counts(nat_dir / "series.mzfeat"), state_counts(wasm_dir / "series.mzfeat")
    assert nat == got, (nat, got)
    state, area = (cell_array(nat_dir / "series.mzfeat", *a) for a in (("state", "B"), ("area", "d")))
    files = len(lr_replicates)
    filled = [(i % files, area[i]) for i, s in enumerate(state) if s == 2]
    assert len(set(filled)) == len(filled), "the same area is in two rows of a file"
    assert nat.get(2, 0) == FILLED_CELLS, nat
