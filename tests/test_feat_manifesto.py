"""feat-manifesto.js: a manifest that cannot be fetched (network or server error) is asked again; a missing one (404) is answered once as empty."""
import shutil
import subprocess
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "feat-manifesto.js"
pytestmark = pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")

SCRIPT = f"""
import {{ featManifest }} from {JS.as_uri()!r};
const answers = [() => Promise.reject(new TypeError("offline")), () => ({{ ok: false, status: 503 }}), () => ({{ ok: true, json: async () => ({{ a: 1 }}) }})];
let calls = 0;
globalThis.fetch = async () => answers[calls++]();
const base = "http://x/wasm-feat/";
const out = [await featManifest(base), await featManifest(base), await featManifest(base), await featManifest(base)];
console.log(JSON.stringify({{ out, calls }}));
"""

SCRIPT_404 = f"""
import {{ featManifest }} from {JS.as_uri()!r};
let calls = 0;
globalThis.fetch = async () => {{ calls++; return {{ ok: false, status: 404 }}; }};
const base = "http://x/wasm-feat/";
console.log(JSON.stringify({{ out: [await featManifest(base), await featManifest(base)], calls }}));
"""


def run(script):
    r = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    return r.stdout.strip().splitlines()[0]


def test_a_failed_fetch_is_retried_and_a_good_one_is_kept():
    # offline, 503, then the real manifest: the fourth request reuses it
    assert run(SCRIPT) == '{"out":[{},{},{"a":1},{"a":1}],"calls":3}'


def test_a_missing_manifest_is_asked_only_once():
    assert run(SCRIPT_404) == '{"out":[{},{}],"calls":1}'


def test_a_sha_mismatch_refreshes_manifest_and_retries_once(tmp_path):
    # A tab kept open across a deploy holds manifest A; the server now serves wasm B for both URLs until manifest B is fetched.
    js_a = tmp_path / "a.js"
    js_b = tmp_path / "b.js"
    js_a.write_text('export default async () => {}; export const ver = "A";\n')
    js_b.write_text('export default async ({ module_or_path }) => { globalThis.loaded = new TextDecoder().decode(module_or_path); }; export const ver = "B";\n')
    script = f"""
import crypto from "node:crypto";
import {{ featModule }} from {JS.as_uri()!r};
const h = s => crypto.createHash("sha256").update(s).digest("hex");
const oldBytes = Buffer.from("wasm-old");
const newBytes = Buffer.from("wasm-new");
const manA = {{ mod: {{ wasm: "a.wasm", js: {js_a.name!r}, sha256: h(oldBytes) }} }};
const manB = {{ mod: {{ wasm: "b.wasm", js: {js_b.name!r}, sha256: h(newBytes) }} }};
const seen = [];
let manCalls = 0;
globalThis.fetch = async (url, init) => {{
  const u = String(url);
  seen.push([u.split("/").pop(), init?.cache || "default"]);
  if (u.endsWith("/manifest.json")) {{
    manCalls++;
    return {{ ok: true, json: async () => manCalls === 1 ? manA : manB }};
  }}
  if (u.endsWith("/a.wasm") || u.endsWith("/b.wasm")) {{
    return {{ ok: true, arrayBuffer: async () => newBytes.buffer.slice(newBytes.byteOffset, newBytes.byteOffset + newBytes.byteLength) }};
  }}
  return {{ ok: false, status: 404 }};
}};
const base = new URL({(tmp_path.as_uri() + "/")!r});
const m1 = await featModule(base, "mod");
const m2 = await featModule(base, "mod");
console.log(JSON.stringify({{ ver: [m1.ver, m2.ver], loaded: globalThis.loaded, seen }}));
"""
    import json
    got = json.loads(run(script))
    assert got["ver"] == ["B", "B"]
    assert got["loaded"] == "wasm-new"
    assert got["seen"][:4] == [
        ["manifest.json", "default"],
        ["a.wasm", "default"],
        ["manifest.json", "no-cache"],
        ["b.wasm", "no-cache"],
    ]


def test_a_persistent_sha_mismatch_throws_sha():
    script = f"""
import crypto from "node:crypto";
import {{ featModule }} from {JS.as_uri()!r};
const h = s => crypto.createHash("sha256").update(s).digest("hex");
const bad = Buffer.from("corrupt");
const man = {{ mod: {{ wasm: "a.wasm", js: "a.js", sha256: h("good") }} }};
let manCalls = 0, wasmCalls = 0;
globalThis.fetch = async (url) => {{
  const u = String(url);
  if (u.endsWith("/manifest.json")) {{ manCalls++; return {{ ok: true, json: async () => man }}; }}
  wasmCalls++;
  return {{ ok: true, arrayBuffer: async () => bad.buffer.slice(bad.byteOffset, bad.byteOffset + bad.byteLength) }};
}};
let msg = "";
try {{ await featModule(new URL("http://x/wasm-feat/"), "mod"); }} catch (e) {{ msg = e.message; }}
console.log(JSON.stringify({{ msg, manCalls, wasmCalls }}));
"""
    assert run(script) == '{"msg":"sha","manCalls":2,"wasmCalls":2}'

