"""tools/linux_notices.py: the licence texts of the system libraries travel in the AppImage, and desktop.yml stages them before the build and checks them after it."""
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import linux_notices as ln  # noqa: E402

WORKFLOW = (ROOT / ".github/workflows/desktop.yml").read_text(encoding="utf-8")


PACKAGES = ["libcap2", "libdbus-1-3"]


def share(tmp, skip=()):
    for pkg in set(PACKAGES) - set(skip):
        (tmp / "doc" / pkg).mkdir(parents=True)
        (tmp / "doc" / pkg / "copyright").write_text(pkg)
    (tmp / "common-licenses").mkdir(parents=True)
    (tmp / "common-licenses/LGPL-2.1").write_text("text")
    (tmp / "common-licenses/LGPL").symlink_to("LGPL-2.1")
    return tmp


def test_stage_copies_real_files_and_names_what_is_not_there(tmp_path):
    out = tmp_path / "out"
    assert ln.stage(out, PACKAGES, share(tmp_path / "a")) == []
    assert (out / "doc/libdbus-1-3/copyright").read_text() == "libdbus-1-3"
    assert (out / "doc/mz-lab/copyright").read_bytes() == (ROOT / "LICENSE").read_bytes()
    assert (out / "common-licenses/LGPL").read_text() == "text" and not (out / "common-licenses/LGPL").is_symlink()
    files = ln.config(out)["bundle"]["linux"]["appimage"]["files"]
    assert set(files) == {"/usr/share/doc", "/usr/share/common-licenses"} and all(Path(p).is_dir() for p in files.values())
    assert ln.stage(out, PACKAGES, share(tmp_path / "b", skip=["libcap2"])) == ["libcap2"]


def test_closure_follows_dependencies_alternatives_and_virtual_names():
    rows = "\n".join(["libgtk-3-0t64|libgtk-3-0 (= 3)|libc6 (>= 2), liba1:any | liba2, libgone, ", "libc6||, ", "liba2||libgtk-3-0, ", "other||libc6, "])
    assert ln.closure(rows) == ["liba2", "libc6", "libgtk-3-0t64"]


def test_check_names_the_library_whose_package_has_no_text(tmp_path):
    lib, doc = tmp_path / "usr/lib", tmp_path / "usr/share/doc/liba1"
    lib.mkdir(parents=True), doc.mkdir(parents=True)
    (doc / "copyright").write_text("x")
    owners = {"liba.so.1": {"liba1"}, "liba.so": {"liba-dev"}, "libb.so.2": {"libb2"}}
    for n in [*owners, "libours.so"]:
        (lib / n).write_text("")
    assert ln.unlicensed(tmp_path, lambda names: {n: owners[n] for n in names if n in owners}) == {"libb.so.2": ["libb2"]}


def test_the_workflow_stages_before_the_build_and_checks_after():
    steps = [WORKFLOW.index(s) for s in ("linux_notices.py --stage", "cargo tauri build --features app", "linux_notices.py --check")]
    assert steps == sorted(steps) and "${{ env.NOTICES_CONFIG }}" in WORKFLOW


def test_deb_has_the_debian_copyright_file():
    files = json.loads((ROOT / "crates/mzlab-desktop/tauri.conf.json").read_text(encoding="utf-8"))["bundle"]["linux"]["deb"]["files"]
    for target, source in files.items():
        if target.startswith("/usr/share/doc/mz-lab/"):
            assert (ROOT / "crates/mzlab-desktop" / source).is_file(), source
    assert "/usr/share/doc/mz-lab/copyright" in files
