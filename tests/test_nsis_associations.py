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


def test_the_installer_closes_only_mzlab_and_before_it_changes_anything():
    """The step of the Tauri template closes every program that has mzlab.exe open, services of Windows too (issue 9153): ours must take its place."""
    hooks = (APP / "windows/associations.nsh").read_text(encoding="utf-8")
    for hook in ("NSIS_HOOK_PREINSTALL", "NSIS_HOOK_PREUNINSTALL"):
        body = re.search(rf"^!macro {hook}\n(.*?)^!macroend", hooks, re.S | re.M)[1]
        assert -1 < body.find("CheckIfAppIsRunning") < body.find("MZLAB_EACH"), hook
    assert '!include "${TAURIDIR}\\windows\\close-app.nsh"' in hooks
    ours = (APP / "windows/close-app.nsh").read_text(encoding="utf-8")
    assert "!macroundef CheckIfAppIsRunning" in ours
    close = re.search(r"^!macro MZLAB_CLOSE_OWN\n(.*?)^!macroend", ours, re.S | re.M)[1]
    assert ours.count("RmShutdown(") == close.count("RmShutdown(") == 1
    assert "RestartManager_RegisterFile" not in close      # with the file, Windows would close whoever has it open
    say = ours.index("MessageBox MB_OK|MB_ICONEXCLAMATION|MB_TOPMOST $MzlabStop")
    assert ours.index("nsis_tauri_utils::RunAsUser") < ours.index("SetWindowPos(p $HWNDPARENT, p -1") < say      # the old version is open again and does not cover the message
