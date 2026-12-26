"""Where a test is waiting when tools/verifica.py is about to stop it for its time cap: on SIGUSR1 it prints the lines of the test, which a plain traceback misses
(the synchronous Playwright runs the test in a greenlet, and the main thread shows only its own loop). Not on Windows, which has no such signal."""
import gc
import signal
import traceback


def _say(_num, frame):
    stacks = [frame] + [g.gr_frame for g in gc.get_objects() if type(g).__name__ == "greenlet" and g.gr_frame is not None]
    lines = [f"  {f.filename.replace(chr(92), '/').split('/')[-1]}:{f.lineno} {f.line}" for top in stacks for f in traceback.extract_stack(top) if "tests_e2e" in f.filename.replace("\\", "/") and f.name != "_say"]
    print("STUCK AT\n" + "\n".join(dict.fromkeys(lines)), flush=True)


if hasattr(signal, "SIGUSR1"):
    signal.signal(signal.SIGUSR1, _say)
