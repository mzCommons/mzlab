"""The readers modules (crates/mzlab-lettori-wasm, one .wasm per family) stay modules of their own: their size limits do not go up, the engine (mzlab-wasm) does not name them,
every family has its feature, and built readers follow the same cap tolerance as CI."""
import re
import sys
import warnings
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import moduli  # noqa: E402

FAMIGLIE = ("aperti", "mzxml", "andi", "hdf5", "mzpeak", "thermo", "thermo-cold", "agilent", "sciex", "sciex-cold", "waters", "shimadzu", "bruker", "brukerbaf", "brukerflex", "brukeryep", "uimf", "valida", "wiffwrite", "sciexmetodo", "zstd")


def tabella():
    return {n.removeprefix("lettori-"): r["tetto"] for n, r in moduli.load_manifests().items() if r["parte"] == "lettori"}


def test_the_families_have_their_data():
    # the caps live in tools/moduli/lettori-*.toml (`moduli.py --verify --base` stops a rise of more than 10 %)
    assert set(tabella()) == set(FAMIGLIE)


def test_the_engine_does_not_name_the_modules():
    t = (ROOT / "crates/mzlab-wasm/Cargo.toml").read_text(encoding="utf-8")
    assert "mzlab-lettori" not in t and "estesi" not in t


def test_the_engine_writes_what_the_modules_send():
    # the precursors, the maker's totals and the cvParams of a scan cross the session (`transport::encode_extra`): without `precursori` the engine
    # would drop them and the site would write another mzML and other rows than the app and the CLI
    t = (ROOT / "crates/mzlab-wasm/Cargo.toml").read_text(encoding="utf-8")
    assert re.search(r'^mzlab-core = .*"precursori"', t, re.M)


def test_every_family_has_its_feature():
    for crate in ("mzlab-lettori", "mzlab-lettori-wasm"):
        c = (ROOT / "crates" / crate / "Cargo.toml").read_text(encoding="utf-8")
        for f in FAMIGLIE:
            if f in ("valida", "wiffwrite", "sciexmetodo", "sciex-cold") and crate == "mzlab-lettori":    # these read no maker's format through the readers crate
                continue
            assert re.search(rf"^{f} = ", c, re.M), (crate, f)


def _check_size(family, size, cap):
    limit = moduli.tollerato(cap)
    assert size <= limit, f"{family}: {size} bytes exceeds {limit} bytes (cap {cap} plus 5%)"
    if size >= cap:
        warnings.warn(f"{family}: {size} bytes at or above cap {cap}, within the 5% tolerance", stacklevel=2)


def test_reader_cap_boundaries():
    # A non-round cap catches rounding up and applying the tolerance twice.
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        _check_size("sample", 100, 101)
    for size in (101, 106):
        with pytest.warns(UserWarning, match="sample.*within the 5% tolerance"):
            _check_size("sample", size, 101)
    with pytest.raises(AssertionError, match="sample.*exceeds 106"):
        _check_size("sample", 107, 101)


def test_built_within_the_cap():
    for f, n in tabella().items():
        w = ROOT / "site/static/wasm-lettori" / f / "mzlab_lettori_wasm_bg.wasm"
        if w.exists():
            _check_size(f, w.stat().st_size, n)


def test_costruzione_chiamata_da_build_feat():
    assert "tools/build_lettori_wasm.sh" in (ROOT / "tools/build_feat_wasm.sh").read_text(encoding="utf-8")


def test_extended_steps_one_list():
    """The extra wasm-opt passes live in tools/wasm_opt.sh only; the readers and the engine/libraries steps of the four workflows name them as `@motore` (the readers use `@estesi`)."""
    sh = (ROOT / "tools/wasm_opt.sh").read_text(encoding="utf-8")
    assert re.search(r'^estesi="--converge .*--low-memory-unused', sh, re.M)
    assert all(r["wasm_opt"] == "@estesi" for n, r in moduli.load_manifests().items() if r["parte"] == "lettori")
    assert "--converge" not in (ROOT / "tools/build_lettori_wasm.sh").read_text(encoding="utf-8")
    for wf in ("pages", "sito-rust", "release", "notte"):
        rows = [r for r in (ROOT / f".github/workflows/{wf}.yml").read_text(encoding="utf-8").splitlines() if "tools/wasm_opt.sh site/static" in r]
        assert len(rows) == 2 and all(r.rstrip().endswith("@motore") for r in rows), (wf, rows)


def test_wasm_opt_expands_extended(tmp_path):
    """`@estesi` becomes the passes (and is never passed on as such) to the wasm-opt it runs; checked with a stand-in wasm-opt that writes its arguments."""
    import shutil
    import subprocess

    if not shutil.which("flock") or not shutil.which("bash"):
        return
    rt = tmp_path / "rt"
    (rt / "binaryen-133/bin").mkdir(parents=True)
    fake = rt / "binaryen-133/bin/wasm-opt"
    fake.write_text(f'#!/usr/bin/env bash\necho "$@" > {tmp_path}/args\n')
    fake.chmod(0o755)
    (rt / "binaryen-133/installato").write_text("")
    wasm = tmp_path / "m_bg.wasm"
    wasm.write_bytes(b"\0asm\1\0\0\0")
    env = {"PATH": "/usr/bin:/bin:/usr/local/bin", "RUNNER_TEMP": str(rt)}
    r = subprocess.run(["bash", str(ROOT / "tools/wasm_opt.sh"), str(wasm), "1000", "t", "@estesi"], env=env, capture_output=True, text=True, cwd=ROOT)
    assert r.returncode == 0, r.stdout + r.stderr
    args = (tmp_path / "args").read_text().split()
    assert "@estesi" not in args and "--low-memory-unused" in args and "--converge" in args and args[0] == "-O3"
    r = subprocess.run(["bash", str(ROOT / "tools/wasm_opt.sh"), str(wasm), "1000", "t", "@motore"], env=env, capture_output=True, text=True, cwd=ROOT)
    args = (tmp_path / "args").read_text().split()
    assert r.returncode == 0 and "@motore" not in args and "--reorder-functions" in args and "--const-hoisting" not in args and "--converge" not in args
    r = subprocess.run(["bash", str(ROOT / "tools/wasm_opt.sh"), str(wasm), "1000", "t"], env=env, capture_output=True, text=True, cwd=ROOT)
    assert r.returncode == 0 and "--converge" not in (tmp_path / "args").read_text()


def _minimal_data(b: bytes):
    """The lowest address of an active data segment of a .wasm (None without any)."""
    def leb(i):
        r = s = 0
        while True:
            x = b[i]
            i += 1
            r |= (x & 0x7F) << s
            s += 7
            if not x & 0x80:
                return r, i

    i, minimo = 8, None
    while i < len(b):
        sid = b[i]
        sz, j = leb(i + 1)
        if sid == 11:
            n, k = leb(j)
            for _ in range(n):
                flag, k = leb(k)
                if flag != 0 or b[k] != 0x41:
                    return minimo  # a passive or multi-memory segment: not the layout of rustc
                off, k = leb(k + 1)
                minimo = off if minimo is None else min(minimo, off)
                k += 1
                ln, k = leb(k)
                k += ln
        i = j + sz
    return minimo


def test_the_memory_below_1024_is_not_data():
    """`--low-memory-unused` is safe because rustc links the stack first: no data lives below 1024 (the .wasm built here or by the CI, when present)."""
    for w in [*(ROOT / "target/wasm32-unknown-unknown/release").glob("mzlab_*.wasm"), *(ROOT / "site/static").glob("wasm*/**/*_bg.wasm")]:
        m = _minimal_data(w.read_bytes())
        assert m is None or m >= 1024, (w.name, m)
