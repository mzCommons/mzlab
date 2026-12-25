"""controlla_rust.py --only-fmt: the pre-push path judges fmt against the base (only NEW differences fail) and never touches the base."""
import importlib.util
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def load():
    spec = importlib.util.spec_from_file_location("controlla_rust", ROOT / "tools" / "controlla_rust.py")
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def test_new_fmt_blocked_and_base_allowed():
    m = load()
    base = {"clippy": {"a.rs::clippy::x": 3}, "fmt": ["old.rs"]}
    assert m.peggiori({"clippy": {}, "fmt": ["old.rs"]}, base) == []
    assert m.peggiori({"clippy": {}, "fmt": ["old.rs", "new.rs"]}, base) == ["NEW fmt difference: new.rs (run `cargo fmt`)"]


def test_solo_fmt_non_riscrive_la_base():
    r = subprocess.run([sys.executable, str(ROOT / "tools" / "controlla_rust.py"), "--only-fmt", "--update"], capture_output=True, text=True)
    assert r.returncode != 0 and "cannot rewrite the base" in r.stderr


def test_pre_pr_fast_uses_the_base():
    testo = (ROOT / "tools" / "pre_pr.py").read_text(encoding="utf-8")
    assert '"--only-fmt"' in testo and '"cargo", "fmt", "--all", "--check"' not in testo


def test_code_that_does_not_compile_is_an_error_and_a_clippy_lint_is_not():
    def msg(level, code, text):
        return json.dumps({"reason": "compiler-message", "target": {"name": "t"}, "message": {
            "level": level, "code": code and {"code": code}, "message": text, "spans": [{"is_primary": True, "file_name": "src/a.rs", "line_start": 7}]}})
    out = "\n".join([msg("error", "E0063", "missing field `x`"), msg("error", "clippy::eq_op", "equal"), msg("warning", "dead_code", "unused"),
                     msg("error", None, "aborting due to 1 previous error"), msg("error", None, "expected one of `;`"), "not json"])
    assert load().broken(out) == ["DOES NOT COMPILE: src/a.rs:7: missing field `x`", "DOES NOT COMPILE: src/a.rs:7: expected one of `;`"]
