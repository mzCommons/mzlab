"""The network canary of tests_e2e/local_canary.py finds a marker in every place and encoding it claims to, ignores a clean request, and never prints a payload.
No browser: records are built by hand (the e2e tests_e2e/e2e_zero_egress.py feeds it the real requests of the page)."""
import base64, json, sys
from pathlib import Path
from urllib.parse import quote

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tests_e2e"))
import local_canary as lc  # noqa: E402

M = lc.MARKERS["file"]
OTHER = lc.MARKERS["meta"]


def rec(url="https://example.test/x", body=None, headers=None, method="POST", via="page"):
    return {"url": url, "method": method, "headers": headers or {}, "body": body, "via": via}


def test_markers_are_invented_and_distinct():
    assert M != OTHER and M.startswith("CnrZq7") and OTHER.startswith("CnrZq7")


def test_clean_request_has_no_finding():
    assert lc.leaks(rec("https://example.test/a?b=c", body=b'{"title":"hello"}', headers={"content-type": "application/json"})) == []


def test_url_places():
    assert ("file", "path", "literal") in lc.leaks(rec(f"https://example.test/{M}.mzML", method="GET"))
    assert ("file", "query", "literal") in lc.leaks(rec(f"https://example.test/a?name={M}", method="GET"))
    assert any(f[:2] == ("file", "query") for f in lc.leaks(rec(f"https://example.test/a?name={quote(M)}", method="GET")))      # the query is decoded once: the finding is the literal
    assert any(f[:2] == ("file", "query") for f in lc.leaks(rec(f"https://example.test/a?name={quote(quote(M, safe=''), safe='')}", method="GET")))


def test_header_and_body_places():
    assert ("meta", "header", "literal") in lc.leaks(rec(headers={"x-trace": OTHER}))
    assert any(f[:2] == ("file", "body") for f in lc.leaks(rec(body=json.dumps({"name": M}).encode())))      # ensure_ascii cuts the accent: the head shows
    assert ("file", "body", "json-escape") in lc.leaks(rec(body="".join("\\u%04x" % ord(c) for c in M).encode()))
    assert ("file", "body", "hex") in lc.leaks(rec(body=M.encode().hex().encode()))
    assert ("file", "body", "utf16le") in lc.leaks(rec(body=M.encode("utf-16-le")))


def test_base64_at_every_offset():
    for k in range(3):
        blob = base64.b64encode(b"x" * k + M.encode() + b"tail-bytes").decode().encode()
        assert any(f[:2] == ("file", "body") and f[2].startswith("base64") for f in lc.leaks(rec(body=blob))), k
        urlsafe = base64.urlsafe_b64encode(b"x" * k + M.encode() + b"?>?>").decode().encode()
        assert any(f[:2] == ("file", "body") for f in lc.leaks(rec(body=urlsafe))), k


def test_case_is_ignored_in_text_not_in_base64():
    assert any(f[:2] == ("file", "body") for f in lc.leaks(rec(body=M.upper().encode())))
    assert not lc.leaks(rec(body=base64.b64encode(b"clean text without any marker").upper()))


def test_blind_detector_is_reported():
    good = [("query", rec(f"https://example.test/a?q={M}", method="GET"), ("file", "query")), ("body", rec(body=M.encode()), ("file", "body"))]
    assert lc.blind(good) == []
    bad = [("body", rec(body=b"clean"), ("file", "body"))]
    assert lc.blind(bad) == ["body"]
    assert lc.blind(good, markers={"file": {"literal": b"zzz-not-the-marker"}}) == ["query", "body"]


def test_redact_never_repeats_the_payload():
    r = rec(f"https://example.test/{M}.mzML?secret={OTHER}", body=(M + OTHER).encode())
    line = lc.redact(r)
    assert M not in line and OTHER not in line and "<file>" in line and "query=" in line and "body=" in line


class FakeRequest:
    def __init__(self, url, method="GET", data=None):
        self.url, self.method, self.post_data_buffer, self.headers, self.frame, self.resource_type = url, method, data, {}, None, "fetch"


class FakeContext:
    def __init__(self): self.handlers = {}; self.routes = []
    def on(self, name, fn): self.handlers[name] = fn
    def route(self, pattern, fn): self.routes.append((pattern, fn))


class FakeRoute:
    def __init__(self, url): self.request = FakeRequest(url); self.out = None
    def continue_(self): self.out = "continue"
    def fulfill(self, **k): self.out = ("fulfill", k["status"])


def test_capture_classes_and_stub():
    ctx = FakeContext(); cap = lc.Capture(ctx, 8999)
    for q in (FakeRequest("http://127.0.0.1:8999/static/app.js"), FakeRequest("http://127.0.0.1:8999/api/run"), FakeRequest("http://127.0.0.1:8999/log", "POST", b"x"),
              FakeRequest("https://elsewhere.test/p", "POST", M.encode()), FakeRequest("blob:http://127.0.0.1:8999/abc")):
        ctx.handlers["request"](q)
    assert [cap.classify(r) for r in cap.network()] == ["static", "local-api", "transfer", "foreign"]
    assert [r["url"] for r in cap.foreign()] == ["https://elsewhere.test/p"] and cap.records[3]["via"] == "worker"
    own, other = FakeRoute("http://127.0.0.1:8999/x"), FakeRoute("https://elsewhere.test/p")
    ctx.routes[0][1](own); ctx.routes[0][1](other)
    assert own.out == "continue" and other.out == ("fulfill", 204)
    assert json.loads(lc.summary(cap.network(), cap)) == {"foreign": 1, "local-api": 1, "static": 1, "transfer": 1}
