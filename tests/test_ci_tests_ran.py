"""tools/ci_tests_ran.py finds a `#[test]` that no program of a Rust CI job ran; tools/ci_binari_test.py writes the list it reads."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import ci_binari_test  # noqa: E402
import ci_tests_ran  # noqa: E402


def crate(root: Path, files: dict[str, str]) -> None:
    for name, text in files.items():
        f = root / "crates" / "a" / name
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")


def test_a_test_behind_a_feature_or_outside_every_module_is_found(tmp_path):
    crate(tmp_path, {
        "src/lib.rs": "#[test]\nfn runs() {}\n    #[test]\n    #[should_panic]\n    fn panics() {}\n// #[test] in a comment\nfn helper() {}\n",
        "tests/gated.rs": '#![cfg(feature = "x")]\n#[test]\nfn gated() {}\n',
        "tests/twin.rs": "#[test]\nfn runs() {}\n",
    })
    ran = ["crate a", "test a a tests::runs", "test a a tests::panics"]
    assert ci_tests_ran.missing(ran, tmp_path) == ["crates/a/src/lib.rs or crates/a/tests/twin.rs: runs", "crates/a/tests/gated.rs: gated"]
    assert ci_tests_ran.missing([*ran, "test a gated gated", "test a twin runs"], tmp_path) == []
    # a crate of which only some targets were asked for is not judged
    assert ci_tests_ran.missing(ran[1:], tmp_path) == []


def test_the_runner_writes_the_names_and_the_crates_tested_whole(tmp_path):
    out = "test tests::one ... ok\ntest tests::two - should panic ... ok\ntest tests::three ... ignored, slow\ntest result: ok. 2 passed; 0 failed; 1 ignored\n"
    done = [("a::unit [lib]", 0, out, 0.1)]
    f = tmp_path / "ran"
    ci_binari_test.record(f, ["--locked", "-p", "a", "-p", "b"], done)
    ci_binari_test.record(f, ["-p", "c", "--test", "t"], [])
    assert f.read_text().splitlines() == ["test a unit tests::one", "test a unit tests::two", "test a unit tests::three", "crate a", "crate b"]


def test_the_files_that_run_elsewhere_exist():
    assert all((ci_tests_ran.ROOT / f).is_file() for f in ci_tests_ran.ELSEWHERE)
