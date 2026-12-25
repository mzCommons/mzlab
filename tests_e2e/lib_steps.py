"""The steps of a browser test: `step(name, fn)` runs `fn` and keeps (name, "ok") or (name, "FAIL line N: the error"), N being the line of the test that failed.

    step = steps = Steps()
    step("the menu opens", lambda: pg.click("#menu"))
    sys.exit(any(s != "ok" for _, s in steps))
"""
import sys
import traceback


class Steps(list):
    """The results in order. `show` prints each one as it ends; `failed` is a list that also gets the name of each failed step."""
    def __init__(self, show=False, failed=None):
        super().__init__()
        self.show, self.failed = show, failed

    def __call__(self, name, fn):
        try:
            fn()
            result = "ok"
        except Exception as e:      # a failed step does not stop the test: the next ones still say what works
            lines = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith(sys.argv[0].rsplit("/", 1)[-1])]
            result = f"FAIL line {lines[-1] if lines else '?'}: " + (" ".join(str(e).split()) or repr(e))[:1500]
            if self.failed is not None: self.failed.append(name)
        self.append((name, result))
        if self.show: print("  ", (name, result))
