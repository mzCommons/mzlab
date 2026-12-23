"""Scratch: starts the app with no file, says when and how it ends, and prints the crash report of the system."""
import json, os, platform, subprocess, tarfile, tempfile, time
from pathlib import Path
print(platform.platform(), subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string", "machdep.cpu.features", "machdep.cpu.leaf7_features", "hw.memsize", "hw.ncpu"], capture_output=True, text=True).stdout)
tmp = Path(tempfile.mkdtemp())
tar = next(Path("bundle").rglob("*.app.tar.gz")); tarfile.open(tar).extractall(tmp)
exe = next(next(tmp.glob("*.app")).glob("Contents/MacOS/*"))
rep = Path.home() / "Library/Logs/DiagnosticReports"
sysrep = Path("/Library/Logs/DiagnosticReports")
for n in range(6):
    before = set(rep.glob("*")) | set(sysrep.glob("*"))
    home = tmp / f"home{n}"; home.mkdir()
    log = open(tmp / "err.txt", "w+b"); t0 = time.monotonic()
    p = subprocess.Popen([str(exe)], env=dict(os.environ, HOME=str(home), RUST_BACKTRACE="1"), stdout=log, stderr=log)
    try:
        p.wait(60); how = f"ENDED code {p.returncode}"
    except subprocess.TimeoutExpired:
        how = "alive"; p.kill(); p.wait()
    print(f"== start {n}: {how} after {time.monotonic() - t0:.1f} s", flush=True)
    log.seek(0); print(log.read().decode(errors="replace")[-3000:], flush=True)
    if how == "alive": continue
    time.sleep(15)
    new = [f for d in (rep, sysrep, home / "Library/Logs/DiagnosticReports") if d.exists() for f in d.glob("*") if f not in before]
    print("reports", [f.name for f in new])
    for f in new[:2]:
        t = f.read_text(errors="replace")
        try:
            d = json.loads(t.split("\n", 1)[1])
            print(json.dumps({k: d.get(k) for k in ("procName", "exception", "termination", "asi", "faultingThread", "lastExceptionBacktrace")})[:5000])
            im = d["usedImages"]
            for i, th in enumerate(d["threads"]):
                if i == d.get("faultingThread") or th.get("triggered"):
                    for fr in th["frames"][:45]:
                        print("  ", im[fr["imageIndex"]].get("name"), fr.get("symbol"), fr.get("symbolLocation"), hex(fr["imageOffset"]))
        except Exception as e:
            print("unparsed", e, t[:3000])
    if n >= 2: break
