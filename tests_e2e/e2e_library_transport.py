"""The compressed library packages (`transport` mzlt/1) in the page: cold install, resume after a cut, stale and damaged pieces, wrong hashes, malformed metadata,
no connection, a window without file storage. The installed file must be the complete one byte by byte and give the same search results.
The other half is crates/mzlab-desktop/tests/download_slim.rs. Every value is invented. Needs the site (tools/build_site.py) and the `zstd` program."""
# covers: mzlab/web/libreria-scarica.js, mzlab/web/libreria-worker.js
import base64
import copy
import hashlib
import json
import os
import shutil
import struct
import sys
import time
from playwright.sync_api import sync_playwright
from lib import ROOT
from lib_faults import FaultyServer, hold_libraries

sys.path.insert(0, str(ROOT / "tools"))
from librerie_zstd import encode  # noqa: E402

errs, PIECE, ID = [], 4096, "test-pos"
OUT = ROOT / "site" / "static" / "librerie"


def step(name, fn):
    try:
        fn(); print("  ", (name, "ok"))
    except Exception as e:  # noqa: BLE001
        print("  ", (name, "FAIL " + str(e)[:500]))


if not (ROOT / "site" / "index.html").exists() or not (ROOT / "site/static/wasm-lib/mzlab_lib_wasm.js").exists():
    print("  ", ("site", "FAIL site/ not built: python tools/prepara_sito.py")); sys.exit(0)
if not shutil.which("zstd"):
    print("  ", ("zstd", "FAIL the zstd program is missing")); sys.exit(0)


def msp(n, shift=0.0):
    """`n` invented spectra with peaks that do not compress to nothing."""
    out, seed = [], 7
    for i in range(n):
        prec, rows = 200.05 + i * 0.731 + shift, []
        for j in range(24):
            seed = (seed * 1103515245 + 12345) % 2**31
            rows.append(f"{50 + (seed % 140000) / 1000 + j / 7:.4f}\t{1 + seed % 997}")
        out.append(f"Name: Entry{i}\nPrecursorMZ: {prec:.4f}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 24\n" + "\n".join(rows) + "\n")
    return "\n".join(out)


def entry_peaks(i):
    """The peaks of entry `i` of `msp`, in m/z order: a query that shares nothing scores under 0.1 and gives no hit (LIB-SCORE-FLOOR)."""
    rows = msp(i + 1).split("Num Peaks: 24\n")[-1].split("\n")
    return sorted([float(v) for v in r.split("\t")] for r in rows if r)


QUERIES = [(230.0, 41), (260.0, 82)]      # precursor, entry of `msp` within the tolerance


def crc32c(data):
    c = 0xFFFFFFFF
    for b in data:
        c ^= b
        for _ in range(8):
            c = c >> 1 ^ (0x82F63B78 if c & 1 else 0)
    return c ^ 0xFFFFFFFF


def slim_of(full):
    """The slim twin of a complete `.mzlib`: without its two index sections, which are the last ones (`complete_index` in Rust is the way back)."""
    n = struct.unpack_from("<I", full, 12)[0]
    rows = [full[36 + 32 * i: 68 + 32 * i] for i in range(n)]
    keep = [r for r in rows if struct.unpack_from("<I", r)[0] not in (4, 5)]
    assert len(keep) == n - 2, n
    end = max(sum(struct.unpack_from("<QQ", r, 8)) for r in keep)
    head = bytearray(full[:36])
    struct.pack_into("<HH", head, 4, 3, 3)
    struct.pack_into("<I", head, 12, len(keep))
    struct.pack_into("<I", head, 32, crc32c(head[:32]))
    head = bytes(head) + b"".join(keep)
    head += struct.pack("<I", crc32c(head))
    return head.ljust(512, b"\0") + full[512:end]


def split(data, folder):
    out = []
    for i in range(0, len(data), PIECE):
        rel, part = f"{folder}/{i // PIECE:03}.bin", data[i:i + PIECE]
        (OUT / rel).parent.mkdir(parents=True, exist_ok=True); (OUT / rel).write_bytes(part)
        out.append({"file": rel, "size": len(part), "sha256": hashlib.sha256(part).hexdigest()})
    return out


def sums(data):
    return {"size": len(data), "sha256": hashlib.sha256(data).hexdigest()}


def package(full, version):
    slim = slim_of(full); wire = encode(slim)
    assert len(wire) < len(slim) < len(full)
    return {"id": ID, "name": "Test ESI+", "version": version, "source": "Test", "source_url": "https://example.org", "license": "CC0", "licenses": {"CC0": 1}, "contributors": {"Test": 1},
            "polarity": 1, "spectra": struct.unpack_from("<I", full, 8)[0], "peaks": struct.unpack_from("<Q", full, 16)[0], **sums(slim), "reader_min": 3, "attribution": "Test", "license_file": f"{ID}/LICENSE.txt", "index": "rebuild",
            "full": sums(full), "pieces": split(slim, ID), "transport": {"format": "mzlt/1", **sums(wire), "pieces": split(wire, ID + "/zstd")}}


JS = """
window.T = {
  at: async (rel, create) => { const parts = rel.split("/"); let d = await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie", { create: true }); for (const q of parts.slice(0, -1)) d = await d.getDirectoryHandle(q, { create: true }); return d.getFileHandle(parts[parts.length - 1], { create }); },
  wipe: async () => { try { await (await navigator.storage.getDirectory()).removeEntry("librerie", { recursive: true }); } catch (e) { /* not there */ } },
  names: async () => { const out = [], walk = async (d, pre) => { for await (const [n, h] of d.entries()) if (h.kind === "directory") await walk(h, pre + n + "/"); else out.push(pre + n); }; try { await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle("librerie"), ""); } catch (e) { /* no folder */ } return out.sort(); },
  read: async rel => { const u = new Uint8Array(await (await (await T.at(rel, false)).getFile()).arrayBuffer()); let s = ""; for (let i = 0; i < u.length; i += 32768) s += String.fromCharCode(...u.subarray(i, i + 32768)); return btoa(s); },
  write: async ([rel, b64]) => { const w = await (await T.at(rel, true)).createWritable(); await w.write(Uint8Array.from(atob(b64), c => c.charCodeAt(0))); await w.close(); },
  download: async () => { const seen = []; try { await LIB.call("catalog"); const r = await LIB.call("download", { ids: ["test-pos"] }, p => seen.push([p.phase || "piece", p.bytes, p.total])); return { done: r.done, failed: r.failed.map(f => f.key), seen }; } catch (e) { return { done: [], failed: [e.key || String(e)], seen }; } },
  search: async ([prec, peaks]) => { const r = await LIB.call("search", { peaks, prec, pol: 1, tol: { v: 5000, unit: "ppm" }, frag: 0.5 }); return JSON.stringify(r.results.map(({ lib, library, file, libs, ...x }) => x)); },
}; 0"""


def catalog(*libs):
    (OUT / "catalogo.json").write_text(json.dumps({"format": "libraries/2", "piece": PIECE, "libraries": libs, "external": []}), encoding="utf-8")


class Bench:
    """The page, its library folder and two versions of one package: `old` (complete file `full`) and `new` (`full2`)."""

    def __init__(self, b, srv):
        self.b, self.srv = b, srv
        self.pg = b.new_context(viewport={"width": 1280, "height": 900}, service_workers="block").new_page()      # the offline copy would answer in place of the server
        self.pg.on("pageerror", lambda e: errs.append(str(e)))
        self.boot(); shutil.rmtree(OUT, ignore_errors=True)
        self.full2, _ = self.built(msp(130, 0.2)); self.full, self.found = self.built(msp(120))
        assert all(json.loads(f) for f in self.found), self.found
        self.new = package(self.full2, "2"); self.new_bin = {p["file"]: (OUT / p["file"]).read_bytes() for p in self.new["pieces"] + self.new["transport"]["pieces"]}
        self.old = package(self.full, "1"); catalog(self.old)

    def boot(self):
        self.pg.wait_for_load_state("networkidle")
        self.pg.goto(self.srv.url); self.pg.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000); self.pg.evaluate(JS)

    def fresh(self):
        self.srv.reset(); self.pg.evaluate("T.wipe()"); self.boot()

    def read(self, rel):
        return base64.b64decode(self.pg.evaluate("T.read", rel))

    def write(self, rel, data):
        self.pg.evaluate("T.write", [rel, base64.b64encode(data).decode()])

    def publish_new(self):
        for k, v in self.new_bin.items():
            (OUT / k).parent.mkdir(parents=True, exist_ok=True); (OUT / k).write_bytes(v)

    def search(self):
        return [self.pg.evaluate("T.search", [p, entry_peaks(i)]) for p, i in QUERIES]

    def built(self, text):
        """The complete library the engine of the page makes from `text`, with the results of a search in it."""
        self.fresh()
        self.pg.evaluate("async t => { await LIB.call('add', { file: new File([t], 'x.msp', { type: 'text/plain' }) }); }", text)
        return self.read(".mzlab/x.msp.mzlib"), self.search()

    def installed(self, data):
        names = self.pg.evaluate("T.names()"); assert f"{ID}.mzlib" in names and not [x for x in names if x.endswith((".piece", ".new"))], names
        assert self.read(f"{ID}.mzlib") == data, "the installed file is not the complete one"
        side = json.loads(self.read(f".mzlab/{ID}.mzlib.pkg.json")); assert side["sha256"] == hashlib.sha256(data).hexdigest(), side

    def same_search(self):
        got = self.search(); assert got == self.found, (got[0][:200], self.found[0][:200])


def installs(t):
    pg, srv, old, full = t.pg, t.srv, t.old, t.full; n = len(old["transport"]["pieces"]); assert n >= 4, n
    wire = [f".mzlab/{ID}.{i:03}.piece" for i in range(n)]

    def cold():
        t.fresh(); r = pg.evaluate("T.download()"); assert r["done"] == [ID] and not r["failed"], r
        assert {k for k in srv.hits if k.endswith(".bin")} == {p["file"] for p in old["transport"]["pieces"]}, srv.hits
        assert [s for s in r["seen"] if s[0] == "piece"][-1][1:] == [old["transport"]["size"]] * 2, r["seen"][-3:]
        t.installed(full); t.same_search()
    step("a cold install asks only the compressed pieces, shows their bytes and gives the complete file and the same search", cold)

    def resume():
        t.fresh(); last = old["transport"]["pieces"][n - 1]["file"]
        srv.plan[last] = lambda k: "cut"
        r = pg.evaluate("T.download()"); assert r["failed"] == ["lib.dl.err.offline"], r
        names = pg.evaluate("T.names()"); assert [x for x in names if x.endswith(".piece")] == wire[:-1] and f"{ID}.mzlib" not in names, names
        t.write(wire[1], bytes(PIECE)); t.write(wire[2], b"short")      # the right size with other bytes, and a piece written in part
        t.boot(); srv.reset()
        r = pg.evaluate("T.download()"); assert r["done"] == [ID], r
        assert sorted(k for k in srv.hits if k.endswith(".bin")) == sorted(old["transport"]["pieces"][i]["file"] for i in (1, 2, n - 1)), srv.hits
        t.installed(full); t.same_search()
    step("after a cut and a reload only the missing, the stale and the partial piece are asked again", resume)

    def drop_once():
        t.fresh(); cut = old["transport"]["pieces"][1]["file"]; srv.plan[cut] = lambda k: "cut" if k == 1 else "ok"
        r = pg.evaluate("T.download()"); assert r["done"] == [ID] and not r["failed"], r
        assert srv.hits[cut] == 2 and sum(srv.hits[p["file"]] for p in old["transport"]["pieces"]) == n + 1, srv.hits
        steps = [s[0] for s in r["seen"]]; assert steps == sorted(steps, key=["piece", "unpack", "index"].index) and set(steps) == {"piece", "unpack", "index"}, steps
        t.installed(full)
    step("a line that drops once is asked again by itself; the page is told of the download, the unpacking and the index, in this order", drop_once)

    def no_network():
        t.fresh(); srv.plan[old["transport"]["pieces"][n - 1]["file"]] = lambda k: "cut"
        pg.evaluate("T.download()")
        t.write(wire[-1], (OUT / old["transport"]["pieces"][n - 1]["file"]).read_bytes()); srv.reset()
        srv.plan.update({p["file"]: (lambda k: "cut") for p in old["transport"]["pieces"]})
        r = pg.evaluate("T.download()"); assert r["done"] == [ID] and not srv.pieces(), (r, srv.hits)
        t.installed(full)
        srv.offline = True; boot_offline = pg.evaluate("T.search", [QUERIES[0][0], entry_peaks(QUERIES[0][1])]); assert boot_offline == t.found[0]
    step("with every piece already here the install needs no piece of the network, and the installed library is searched without it", no_network)


def updates(t):
    pg, srv, new, full, full2 = t.pg, t.srv, t.new, t.full, t.full2

    def refused():
        """An update that fails for any reason leaves the installed library, its record and its search as they are."""
        t.fresh(); assert pg.evaluate("T.download()")["done"] == [ID]
        t.publish_new()
        bad = "0" * 64
        cases = {"wire": (["transport", "sha256"], bad), "slim": (["sha256"], bad), "full": (["full", "sha256"], bad), "damaged piece": None}
        for what, change in cases.items():
            e = copy.deepcopy(new); srv.reset()
            if change:
                at = e
                for k in change[0][:-1]:
                    at = at[k]
                at[change[0][-1]] = change[1]
            else:
                srv.plan[e["transport"]["pieces"][1]["file"]] = lambda k: "corrupt"
            catalog(e); r = pg.evaluate("T.download()")
            assert not r["done"] and len(r["failed"]) == 1 and r["failed"] == ["lib.dl.err.hash"], (what, r)
            assert t.read(f"{ID}.mzlib") == full, what
            assert not [x for x in pg.evaluate("T.names()") if x.endswith(".new")], what
            t.same_search()
        srv.reset(); catalog(new); r = pg.evaluate("T.download()"); assert r["done"] == [ID], r
        t.installed(full2)
    step("an update with a wrong hash at any of the three levels or a damaged piece leaves the old library; the right one replaces it", refused)

    def published_meanwhile():
        t.fresh(); shutil.rmtree(OUT / ID); e = package(full, "1"); catalog(e); pg.evaluate("LIB.call('catalog').then(() => 0)")
        t.publish_new()
        catalog(new)      # the window still holds the list of version 1
        r = pg.evaluate("LIB.call('download', { ids: ['test-pos'] }).then(r => ({ done: r.done, failed: r.failed }))"); assert r["done"] == [ID], r
        t.installed(full2)
    step("a package published again while the window is open is downloaded as it is now", published_meanwhile)

    def metadata():
        t.fresh()
        def edit(fn):
            e = copy.deepcopy(new); fn(e["transport"]); return e
        for what, fn in {"size": lambda t: t.update(size=t["size"] + 1), "path": lambda t: t["pieces"][0].update(file="../x.bin"), "hash": lambda t: t.update(sha256="xyz"),
                         "no pieces": lambda t: t.pop("pieces"), "piece size": lambda t: t["pieces"][0].update(size=-1)}.items():
            catalog(edit(fn)); r = pg.evaluate("T.download()"); assert r["failed"] == ["lib.dl.err.catalog"], (what, r)
        assert not srv.pieces(), srv.hits
        catalog(edit(lambda t: t.update(format="mzlt/9"))); r = pg.evaluate("T.download()"); assert r["done"] == [ID], r      # a transport this page does not know: the slim file
        assert {k for k in srv.hits if k.endswith(".bin")} == {p["file"] for p in new["pieces"]}, srv.hits
        t.installed(full2)
    step("malformed metadata downloads nothing; an unknown transport falls back to the slim file", metadata)

    def no_store():
        path = "/static/libreria-worker.js"
        srv.reset(); catalog(new)
        srv.replace[path] = b"delete FileSystemFileHandle.prototype.createSyncAccessHandle;\n" + (ROOT / "site" / path[1:]).read_bytes()
        try:
            own = t.b.new_context(viewport={"width": 1280, "height": 900}, service_workers="block"); own.add_init_script("window.MZLAB_AUTO_CATALOGS = true"); q = own.new_page()      # nothing cached
            q.goto(srv.url); q.wait_for_function("window.LIB !== undefined && LIB.engine !== undefined", timeout=60000); q.evaluate(JS)
            assert q.evaluate("LIB.call('list').then(r => r.opfs)") is False
            r = q.evaluate("T.download()"); assert r["failed"] == ["lib.dl.err.noStore"] and not srv.pieces(), r
            q.evaluate("LIB.open()"); q.wait_for_function("document.querySelector('#lib-avail-list').innerText.includes('cannot keep libraries')", timeout=20000)
            own.close()
        finally:
            srv.replace.clear()
    step("a window without file storage says so and downloads nothing", no_store)


t0 = time.time()
alone = hold_libraries()
site = FaultyServer(ROOT / "site")
try:
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        bench = Bench(browser, site); installs(bench); updates(bench)
        step("no page errors", lambda: [(_ for _ in ()).throw(AssertionError(str(errs[:3]))) for _ in [0] if errs])
        browser.close()
finally:
    site.close(); shutil.rmtree(OUT, ignore_errors=True)
print("  ", f"{time.time() - t0:.0f} s")
