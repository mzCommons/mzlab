"""Server of the built site whose library pieces can fail on purpose: cut in the middle, one wrong byte, no answer until released, or refused.
The faults are made here and not with Playwright routes: WebKit does not show a route the requests of a worker, and the libraries are downloaded by a worker."""
import functools
import tempfile
import threading
from pathlib import Path

from servi import Handler, Server

FOLDER = "/static/librerie/"


def hold_libraries():
    """Keep the answer until the end of the test: the packages of a test are written in the shared site (FOLDER) and removed after it, so two such tests at once
    take each other's files away. The second one waits here."""
    from flock_util import lock_exclusive
    f = open(Path(tempfile.gettempdir()) / "mzlab-e2e-librerie.lock", "w")
    lock_exclusive(f)
    return f


class FaultyServer:
    """`plan[piece](n)` says what the n-th request of a piece gets: ok, cut (half the bytes), drop (none), corrupt or hold. `hits` counts the requests, `offline` refuses every piece and the catalog."""

    def __init__(self, site):
        self.plan, self.hits, self.offline = {}, {}, False
        self.replace = {}      # path of the site -> bytes served in its place
        self._open, self._lock = threading.Event(), threading.Lock()
        self._srv = Server(("127.0.0.1", 0), functools.partial(_Faulty, self, directory=str(site)))
        self.url = f"http://127.0.0.1:{self._srv.server_address[1]}/"
        threading.Thread(target=self._srv.serve_forever, daemon=True).start()

    def reset(self):
        self.release(); self.plan.clear(); self.hits.clear(); self.offline = False

    def release(self):
        """Answers the held requests; the ones held from now on wait for the next release."""
        self._open.set(); self._open = threading.Event()

    def pieces(self):
        return sum(n for k, n in self.hits.items() if k.endswith(".bin"))

    def close(self):
        self.release(); self._srv.shutdown()

    def _act(self, key):
        with self._lock:
            n = self.hits[key] = self.hits.get(key, 0) + 1
        return self.plan[key](n) if key in self.plan else "ok"


class _Faulty(Handler):
    def __init__(self, faults, *a, **k):
        self.faults = faults
        super().__init__(*a, **k)

    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.path.split("?")[0]
        if path in self.faults.replace:
            return self._send(self.faults.replace[path], self.guess_type(path))
        if not path.startswith(FOLDER):
            return super().do_GET()
        key, wait = path[len(FOLDER):], self.faults._open
        act = "cut" if self.faults.offline else self.faults._act(key)
        file = Path(self.translate_path(path))
        if act == "ok" or not file.is_file():
            return super().do_GET()
        body = file.read_bytes()
        if act == "hold":
            wait.wait(120)
        if act == "corrupt":
            body = bytes([body[0] ^ 0xFF]) + body[1:]
        self._send(body, "application/octet-stream", cut={"cut": 2, "drop": len(body) + 1}.get(act, 0))

    def _send(self, body, kind, cut=0):
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        # a part of the body and a closed connection: without even the headers a browser would ask again by itself
        self.wfile.write(body[: len(body) // cut] if cut else body)
        if cut:
            self.close_connection = True
