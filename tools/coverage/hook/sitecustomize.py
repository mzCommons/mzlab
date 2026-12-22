"""Python loads this at start when tools/coverage/hook is on PYTHONPATH: in an e2e script it starts collect.mjs beside every Chromium that Playwright opens.
The tests and their helpers stay as they are. MZLAB_JS_COVERAGE = folder of the results, one JSON per browser."""
import os
import sys

_OUT = os.environ.get("MZLAB_JS_COVERAGE")
_SCRIPT = next((a for a in sys.orig_argv[1:] if a.endswith(".py")), "")


def _install():
    import select
    import socket
    import subprocess
    from pathlib import Path

    from playwright.sync_api import Browser, BrowserContext, BrowserType, Page, PlaywrightContextManager

    name, collect, running = Path(_SCRIPT).stem, Path(__file__).resolve().parents[1] / "collect.mjs", []

    def answer(p, seconds):
        return bool(select.select([p.stdout], [], [], seconds)[0]) and bool(p.stdout.readline())

    def flush():
        for p in list(running):
            try:
                p.stdin.write(b"\n")
                if not answer(p, 8):
                    running.remove(p)
            except OSError:
                running.remove(p)

    def starter(real):
        def launch(self, *a, **k):
            if self.name != "chromium":
                return real(self, *a, **k)
            with socket.socket() as s:
                s.bind(("127.0.0.1", 0))
                port = s.getsockname()[1]
            k["args"] = [*(k.get("args") or []), f"--remote-debugging-port={port}"]
            b = real(self, *a, **k)
            log = open(Path(_OUT) / f"{name}-{os.getpid()}-{port}.log", "wb")
            p = subprocess.Popen(["node", str(collect), str(port), str(Path(_OUT) / f"{name}-{os.getpid()}-{port}.json")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, bufsize=0)
            if answer(p, 10):
                running.append(p)
            return b
        return launch

    def flushed(real):
        def close(self, *a, **k):
            flush()
            return real(self, *a, **k)
        return close

    BrowserType.launch, BrowserType.launch_persistent_context = starter(BrowserType.launch), starter(BrowserType.launch_persistent_context)
    for c in (Page, BrowserContext, Browser):
        c.close = flushed(c.close)
    PlaywrightContextManager.__exit__ = flushed(PlaywrightContextManager.__exit__)      # a test may leave without closing its browser
    import atexit
    atexit.register(flush)


if _OUT and "tests_e2e" in _SCRIPT and os.path.basename(_SCRIPT).startswith("e2e"):
    _install()
