"""Trial only: the installers as a user without the rights of an administrator, while a program of the administrator reads mzlab.exe for 6 s."""
import ctypes as C, sys, time
from ctypes import wintypes as W
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "crates/mzlab-desktop/tests"))
import installer_check as c  # noqa: E402
A, K = C.WinDLL("advapi32", use_last_error=True), C.WinDLL("kernel32", use_last_error=True)


class SI(C.Structure):
    _fields_ = [("cb", W.DWORD), ("a", W.LPWSTR), ("desktop", W.LPWSTR), ("title", W.LPWSTR)] + [(f"n{i}", W.DWORD) for i in range(8)] + [("show", W.WORD), ("r", W.WORD), ("p", C.c_void_p), ("i", W.HANDLE), ("o", W.HANDLE), ("e", W.HANDLE)]


class PI(C.Structure):
    _fields_ = [("process", W.HANDLE), ("thread", W.HANDLE), ("pid", W.DWORD), ("tid", W.DWORD)]


def limited(line):
    level, token, si, pi, code = W.HANDLE(), W.HANDLE(), SI(), PI(), W.DWORD()
    si.cb = C.sizeof(si)
    assert A.SaferCreateLevel(2, 0x20000, 1, C.byref(level), None), C.get_last_error()
    assert A.SaferComputeTokenFromLevel(level, None, C.byref(token), 0, None), C.get_last_error()
    assert A.CreateProcessAsUserW(token, None, C.create_unicode_buffer(line), None, None, False, 0, None, None, C.byref(si), C.byref(pi)), C.get_last_error()
    K.WaitForSingleObject(pi.process, 200_000); K.GetExitCodeProcess(pi.process, C.byref(code))
    return code.value


print("rights of the limited user: net session answers", limited("cmd /c net session >nul 2>&1"), "(0 = administrator)", flush=True)
for name in ("old", "fixed"):
    exe = c.install(Path("setup.exe").resolve()); un = exe.parent / "uninstall.exe"; was = un.stat().st_mtime_ns
    h = c.holder(exe, 7, 6); t = time.time()
    code = limited(f'"{Path(name + ".exe").resolve()}" /S')
    took = time.time() - t
    print(f"LIMITED {name}: exit code {code} after {took:.1f} s, installed {un.stat().st_mtime_ns != was}, the other program ended with {h.wait(30)} (7 = by itself)", flush=True)
    c.uninstall(exe); c.forget_folder()
