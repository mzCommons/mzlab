"""One icon in the Dock after an update? Real published files, real Dock. Cases:
  old     1.2.0 (swaps the whole .app) updates itself to the published 1.3.0
  new     the last build of main (swaps Contents/ only, the code of 1.3.0) updates itself to the published 1.3.0
  finder  1.2.0 is replaced by 1.3.0 in the Finder, from the .dmg"""
import base64, io, json, os, plistlib, shutil, subprocess, sys, threading, time, urllib.request
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

CASE = sys.argv[1]
APP = Path("/Applications/mzLab.app")
IDENT = "io.github.freeesta.mzlab"
STATE = Path.home() / "Library/Application Support" / IDENT / "selfupdate"
REL = "https://github.com/mzCommons/mzlab/releases/download/"
TMP = Path(os.environ["RUNNER_TEMP"])


def sh(*a, t=90):
    try:
        r = subprocess.run(a, capture_output=True, text=True, timeout=t)
        return (r.stdout + (("ERR " + r.stderr) if r.returncode else "")).strip()
    except subprocess.TimeoutExpired:
        return "TIMEOUT"


def get(url, to):
    urllib.request.urlretrieve(url, to)
    return to


AX = '''tell application "System Events" to tell process "Dock" to tell list 1
set r to ""
repeat with e in UI elements
set n to ""
set u to ""
set g to ""
try
set n to (name of e) as text
end try
try
set u to (value of attribute "AXURL" of e) as text
end try
try
set g to (value of attribute "AXIsApplicationRunning" of e) as text
end try
set r to r & n & " | " & u & " | running " & g & linefeed
end repeat
return r
end tell'''


def version():
    try:
        return plistlib.loads((APP / "Contents/Info.plist").read_bytes())["CFBundleShortVersionString"]
    except OSError:
        return None


def tiles():
    return [x for x in sh("osascript", "-e", AX).splitlines() if "mzlab" in x.lower()]


def dock(label, picture=False):
    print(f"\n== {label}: version {version()}, inode {APP.stat().st_ino if APP.exists() else None}")
    ax = sh("osascript", "-e", AX)
    mine = [x for x in ax.splitlines() if "mzlab" in x.lower()]
    print("tiles in the Dock:", len(mine), *(["\n  " + x for x in mine] or ["(all: " + ax[:600].replace("\n", " / ") + ")"]))
    d = plistlib.loads(subprocess.run(["defaults", "export", "com.apple.dock", "-"], capture_output=True).stdout)
    for k in ("persistent-apps", "recent-apps"):
        for t in d.get(k, []):
            td = t.get("tile-data", {})
            if "mzlab" in str(td.get("file-data", {}).get("_CFURLString", "")).lower() or "mzlab" in str(td.get("file-label", "")).lower():
                print("  ", k, td.get("file-label"), td.get("file-data", {}).get("_CFURLString"), "book" if "book" in td else "no-book", td.get("bundle-identifier"))
    print("processes:", sh("sh", "-c", "ps -axww -o pid=,command= | grep -i '[m]zlab.app' | cut -c1-200"))
    print("lsappinfo:", sh("sh", "-c", f"lsappinfo list | grep -A3 -i 'mzlab' | cut -c1-200"))
    if picture:
        from PIL import Image
        p = TMP / "s.png"
        print("screencapture:", sh("screencapture", "-x", str(p)))
        if p.exists():
            im = Image.open(p).convert("RGB")
            w, h = im.size
            im = im.crop((0, int(h * 0.86), w, h))
            im.thumbnail((1500, 1500))
            b = io.BytesIO(); im.save(b, "JPEG", quality=60)
            print(f"PIC {label} {base64.b64encode(b.getvalue()).decode()}")
    return len(mine)


def wait(what, limit, step=2):
    end = time.time() + limit
    while time.time() < end:
        if what():
            return True
        time.sleep(step)
    return False


def install(targz):
    shutil.rmtree(APP, ignore_errors=True)
    subprocess.run(["tar", "-xzf", str(targz), "-C", "/Applications"], check=True)
    if not APP.exists():
        print(sh("ls", "/Applications"))
    sh("xattr", "-cr", str(APP))


def keep_in_dock():
    tile = "<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>file:///Applications/mzLab.app/</string><key>_CFURLStringType</key><integer>15</integer></dict></dict><key>tile-type</key><string>file-tile</string></dict>"
    sh("defaults", "write", "com.apple.dock", "persistent-apps", "-array-add", tile)
    sh("killall", "Dock")
    print("kept in the Dock:", wait(tiles, 60))
    time.sleep(5)


def running():
    return bool(sh("sh", "-c", "ps -axww -o command= | grep '^/Applications/mzLab.app' | grep -v selfupdate"))


CLICK = '''tell application "System Events" to tell process "mzlab"
set frontmost to true
repeat with e in (entire contents of window 1)
try
if role of e is "AXButton" and ((name of e) as text) starts with "Install" then
click e
return "clicked " & (name of e)
end if
end try
end repeat
return "no button"
end tell'''


def main():
    print(sh("uname", "-m"))
    if CASE == "new":
        install(get(REL + "app-prebuilt/mzLab-latest-Mac-aarch64.app.tar.gz", TMP / "a.tgz"))
    else:
        install(get(REL + "v1.2.0/mzLab-1.2.0-Mac.app.tar.gz", TMP / "a.tgz"))
    first = version()
    keep_in_dock()
    dock("kept, not started")
    env = []
    if CASE == "new":          # the test endpoint makes the app do what the click does; the archive and its signature are the published ones
        pub = TMP / "pub"; pub.mkdir()
        get(REL + "v1.3.0/latest.json", pub / "latest.json")
        srv = ThreadingHTTPServer(("127.0.0.1", 0), lambda *a: SimpleHTTPRequestHandler(*a, directory=str(pub)))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        env = ["--env", f"MZLAB_SELFUPDATE_TEST_ENDPOINT=http://127.0.0.1:{srv.server_address[1]}/latest.json", "--env", f"MZLAB_SELFUPDATE_TEST_RUN={TMP}/answers", "--env", "MZLAB_SELFUPDATE_TEST_ACT=install"]
    print("open:", sh("open", *env, str(APP)))
    wait(running, 60)
    time.sleep(8)
    dock("old version open", picture=True)
    if CASE == "old":          # the steps of 1.2.0 with its own watcher: copy, watcher from the copy, whole folder exchanged, old folder deleted, exit
        import ctypes, json
        prev = STATE / "prev"; shutil.rmtree(prev, ignore_errors=True); prev.mkdir(parents=True)
        subprocess.run(["cp", "-Rp", str(APP), str(prev)], check=True)
        back = prev / "mzLab.app"
        (STATE / "trial.json").write_text(json.dumps({"from": "1.2.0", "to": "1.3.0", "unit": str(APP), "backup": str(back), "quit": False}))
        exe = next((APP / "Contents/MacOS").glob("mz[lL]ab*")).name
        w = subprocess.Popen([str(back / "Contents/MacOS" / exe), "--selfupdate-watch", str(STATE)], stdin=subprocess.PIPE)
        new = TMP / "new"; new.mkdir()
        subprocess.run(["tar", "-xzf", str(get(REL + "v1.3.0/mzLab-1.3.0-Mac.app.tar.gz", TMP / "b.tgz")), "-C", str(new)], check=True)
        print("exchange:", ctypes.CDLL(None, use_errno=True).renamex_np(str(new / "mzLab.app").encode(), str(APP).encode(), 2))
        shutil.rmtree(new)
        sh("sh", "-c", "pkill -f '^/Applications/mzLab.app/Contents/MacOS'; true")
        w.stdin.close()
        time.sleep(5)
    elif CASE == "finder":
        sh("osascript", "-e", f'tell application id "{IDENT}" to quit')
        wait(lambda: not running(), 40)
        get(REL + "v1.3.0/mzLab-1.3.0-Mac.dmg", TMP / "m.dmg")
        print(sh("hdiutil", "attach", "-nobrowse", str(TMP / "m.dmg"))[-200:])
        vol = next(Path("/Volumes").glob("mzLab*"))
        print(sh("osascript", "-e", f'tell application "Finder" to duplicate (POSIX file "{vol}/mzLab.app" as alias) to (POSIX file "/Applications" as alias) with replacing'))
        sh("xattr", "-cr", str(APP))
        print("open:", sh("open", str(APP)))
    print("new version in place:", wait(lambda: version() not in (None, first), 240), version())
    wait(running, 60)
    wait(lambda: not (STATE / "trial.json").exists(), 200)
    time.sleep(10)
    n = dock("after the update", picture=True)
    sh("killall", "Dock"); wait(tiles, 60); time.sleep(6)
    n2 = dock("Dock started again, app open", picture=True)
    for f in ("log", "watch.log"):
        p = STATE / f
        print(f"-- {f}\n" + (p.read_text()[-1800:] if p.exists() else "none"))
    print((TMP / "answers").read_text() if (TMP / "answers").exists() else "")
    sh("osascript", "-e", f'tell application id "{IDENT}" to quit')
    wait(lambda: not running(), 40)
    time.sleep(4)
    m = dock("closed again", picture=True)
    sh("killall", "Dock"); wait(tiles, 60); time.sleep(6)
    m2 = dock("Dock started again, app closed", picture=True)
    print("copies known:", sh("mdfind", f"kMDItemCFBundleIdentifier == '{IDENT}'"))
    print(f"after a new start of the Dock: {n2} open, {m2} closed")
    print(f"\nRESULT {CASE}: {first} -> {version()}, {n} icon(s) while open, {m} after closing")


main()
