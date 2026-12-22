"""The Windows installer hooks (crates/mzlab-desktop/windows/associations.nsh) name the same file types and classes as bundle.fileAssociations: a type
missing there would again be taken from the program that owns it. What the installer does is checked on Windows by crates/mzlab-desktop/tests/installer_check.py."""
import json
import pathlib
import re

APP = pathlib.Path(__file__).resolve().parent.parent / "crates/mzlab-desktop"


def test_the_hooks_cover_every_associated_type():
    conf = json.loads((APP / "tauri.conf.json").read_text(encoding="utf-8"))["bundle"]
    text = (APP / conf["windows"]["nsis"]["installerHooks"]).read_text(encoding="utf-8")
    listed = re.findall(r'!insertmacro \$\{DO\} "([^"]+)" "([^"]+)"', text)
    # the template's class is the association's name, or the extension without one
    want = [(ext, a.get("name", ext)) for a in conf["fileAssociations"] for ext in a["ext"]]
    assert listed == want
