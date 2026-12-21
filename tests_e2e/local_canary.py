"""Network canary: proves that what the user loads stays on the computer, also on the routes the page may use (PRIVACY-LOCAL-CANARY, issue 6072).

A test loads a SYNTHETIC file whose name and metadata hold two markers (nothing real) and records every request the browser makes, workers and frames
included, on a controlled origin (nothing leaves the machine: `Capture` answers every foreign origin itself). `scan` then looks for the markers in the URL, the
query, the headers and the body, literal and encoded (percent, double percent, JSON escape, base64 at the three offsets, hex, UTF-16). A same-origin request is
scanned the same way: the page's own origin is a route out too (a proxy, a log). A call the page answers itself (the `/api/...` routes of the in-page engine)
never reaches the network: `Capture.classify` keeps those apart, so the count of real traffic is not padded with them.

Every check has a positive control: `leaks` of a request that carries a marker must find it, or the detector is blind and the test fails (`blind`).
Failure messages never repeat a payload: `redact` shows the host, the path and the sizes, and each marker as `<marker-name>`.
No playwright import here: tests/test_local_canary.py runs this module in the fast pytest job; the e2e passes the real context in."""
import base64, binascii, json, re
from urllib.parse import quote, quote_plus, urlsplit, parse_qsl

MARKERS = {"file": "CnrZq7 File Mark é", "meta": "CnrZq7 Meta Mark ü"}      # invented words, no real name, sample or compound; spaces and an accent so that the percent forms differ from the literal; `CnrZq7` is easy to grep in a dump


def _forms(marker):
    raw = marker.encode()
    out = {"literal": raw, "lower": marker.lower().encode(), "percent": quote(marker, safe="").encode(), "percent-plus": quote_plus(marker).encode(),
           "percent-twice": quote(quote(marker, safe=""), safe="").encode(), "json-escape": "".join("\\u%04x" % ord(c) for c in marker).encode(),
           "hex": binascii.hexlify(raw), "utf16le": marker.encode("utf-16-le"), "utf16be": marker.encode("utf-16-be")}
    for k in range(3):      # base64 of a text that sits at any of the three byte offsets: only the characters that the neighbours cannot change
        enc = base64.b64encode(b"\0" * k + raw).decode().replace("=", "")
        start, end = (k * 8 + 5) // 6, ((k + len(raw)) * 8) // 6
        out[f"base64+{k}"] = enc[start:end].encode()
        out[f"base64url+{k}"] = enc[start:end].replace("+", "-").replace("/", "_").encode()
    return out


def needles(marker):
    """{label: bytes} every way a marker may travel inside a URL, a header or a body. A second set, `head:`, is the part of the marker before its first non-ASCII
    character: JSON escapes and a case change cut the accented tail, the head still shows."""
    out = _forms(marker)
    head = re.match(r"[\x00-\x7f]*", marker).group(0).strip()
    if head and head != marker: out.update({"head:" + k: v for k, v in _forms(head).items()})
    return {k: v for k, v in out.items() if v}


ALL = {name: needles(m) for name, m in MARKERS.items()}


def _bytes(x):
    return x if isinstance(x, bytes) else b"" if x is None else str(x).encode("utf-8", "replace")


def leaks(rec, markers=ALL):
    """[(marker name, where, encoding)] of a request record {url, method, headers, body}: where = path, query, header or body. Text is compared in lower case
    except base64 (case counts there)."""
    u = urlsplit(rec["url"])
    parts = {"path": _bytes(u.path), "query": _bytes(u.query) + b"&" + b"&".join(_bytes(k) + b"=" + _bytes(v) for k, v in parse_qsl(u.query, keep_blank_values=True)),
             "host": _bytes(u.netloc), "header": b"\n".join(_bytes(k) + b": " + _bytes(v) for k, v in sorted((rec.get("headers") or {}).items())), "body": _bytes(rec.get("body"))}
    found = []
    for name, enc in markers.items():
        for where, hay in parts.items():
            low = hay.lower()
            for label, needle in enc.items():
                if (needle in hay) or (not label.startswith("base64") and needle.lower() in low):
                    found.append((name, where, label)); break
    return found


def redact(rec, markers=ALL):
    """One line for a failure message: method, host, path and the size of query and body; a marker in the path shows as <marker-name>, no value is repeated."""
    u = urlsplit(rec["url"]); path = u.path
    for name, enc in markers.items():
        for label, needle in sorted(enc.items(), key=lambda kv: -len(kv[1])):
            if label.startswith("utf16"): continue
            path = re.sub(re.escape(needle.decode("utf-8", "replace")), f"<{name}>", path, flags=re.I)
    return f"{rec.get('method', 'GET')} {u.scheme}://{u.netloc}{path[:80]} query={len(u.query)}B body={len(_bytes(rec.get('body')))}B via={rec.get('via', '?')}"


def blind(controls, markers=ALL):
    """The positive controls that the detector did not catch. controls = [(label, record, (marker name, where))]; [] = the detector sees every one."""
    return [label for label, rec, (name, where) in controls if not any(f[0] == name and f[1] == where for f in leaks(rec, markers))]


def own_origin(url, port):
    return urlsplit(url).netloc == f"127.0.0.1:{port}"


class Capture:
    """Records every request of a Playwright browser context (pages, workers, frames) into `records`; with `stub` a request to a foreign origin is answered
    here (204, CORS open) so a deliberate leak of a control can be seen without any byte leaving the machine. `via` says who asked: page, worker or
    frame. A `data:` or `blob:` URL is never network. Same-origin requests go on to the test server."""
    def __init__(self, context, port, stub=True):
        self.records, self.port, self.stub = [], port, stub
        context.on("request", self._seen)
        context.route("**/*", self._route)

    def _seen(self, q):
        try: body = q.post_data_buffer
        except Exception: body = None
        try: headers = q.headers
        except Exception: headers = {}
        try: via = "worker" if q.frame is None else "frame" if q.frame.parent_frame else "page"
        except Exception: via = "worker"      # a worker's request has no frame
        self.records.append({"url": q.url, "method": q.method, "headers": headers, "body": body, "via": via, "type": q.resource_type})

    def _route(self, route):
        if not self.stub or own_origin(route.request.url, self.port) or urlsplit(route.request.url).scheme in ("data", "blob"):
            route.continue_(); return
        cors = {"access-control-allow-origin": "*", "access-control-allow-headers": "*", "access-control-allow-methods": "*"}
        route.fulfill(status=204, headers=cors)

    def network(self):
        """The records that went to a network origin or the test server (data and blob URLs are dropped)."""
        return [r for r in self.records if urlsplit(r["url"]).scheme in ("http", "https", "ws", "wss")]

    def foreign(self):
        return [r for r in self.network() if not own_origin(r["url"], self.port)]

    def classify(self, rec):
        """'foreign' = another origin; 'local-api' = a route the page engine answers itself (never leaves, asked of the page's own origin under /api/); 'static' = a file
        of the site; 'transfer' = a same-origin POST/PUT/PATCH or any request with a body, which a static server does not need."""
        u = urlsplit(rec["url"])
        if not own_origin(rec["url"], self.port): return "foreign"
        if rec.get("body") or rec["method"] in ("POST", "PUT", "PATCH"): return "transfer"
        return "local-api" if u.path.startswith("/api/") else "static"


def summary(recs, cap):
    """{class: count} for a failure or a log line."""
    out = {}
    for r in recs: out[cap.classify(r)] = out.get(cap.classify(r), 0) + 1
    return json.dumps(out, sort_keys=True)
