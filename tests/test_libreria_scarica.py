"""The download of the library packages in the page (mzlab/web/libreria-scarica.js) against an in-memory folder and a fake `fetch`, run by node:
pieces checked one by one, a wrong piece fetched again, resume, the whole file checked, the old file kept until the new one is verified, the catalog checked."""
import json
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"


def run(code):
    full = (f"globalThis.CARTELLA=require({str(WEB / 'libreria-cartella.js')!r});globalThis.LIBNET=require({str(WEB / 'libreria-rete.js')!r});LIBNET.SET.waits.fill(1);const S=require({str(WEB / 'libreria-scarica.js')!r});"
            "const crypto=require('crypto');const hex=u=>crypto.createHash('sha256').update(u).digest('hex');"
            f"(async()=>{{{code}}})().then(r=>console.log(JSON.stringify(r)))")
    return json.loads(subprocess.run(["node", "-e", full], check=True, capture_output=True, encoding="utf-8").stdout)


# a package of three pieces whose whole is a valid-looking .mzlib (magic, version 1, minimum reader 1)
SETUP = """
const mk = (fill, ver) => { const w = new Uint8Array(2500).fill(fill); w.set([0x4d, 0x5a, 0x4c, 0x42, 1, 0, 1, 0], 0); const ps = [0, 1, 2].map(i => w.slice(i * 1000, Math.min(2500, i * 1000 + 1000)));
  return { w, ps, pkg: { id: "massbank-pos", version: ver, sha256: hex(w), size: 2500, reader_min: 1, spectra: 7, peaks: 70, polarity: 1, pieces: ps.map((p, i) => ({ file: "massbank-pos/00" + i + ".bin", size: p.length, sha256: hex(p) })) } }; };
const dirMem = () => { const files = {}, d = { files,
  async list(sub = "") { return Object.entries(files).filter(([k]) => (sub ? k.startsWith(sub + "/") && !k.slice(sub.length + 1).includes("/") : !k.includes("/"))).map(([k, v]) => ({ name: k.split("/").pop(), size: v.length, mtime: 1 })); },
  async file(rel) { if (!files[rel]) throw new Error("none " + rel); const b = new Blob([files[rel]]); b.lastModified = 5; return b; },
  async write(rel, data) { files[rel] = data instanceof Blob ? new Uint8Array(await data.arrayBuffer()) : typeof data === "string" ? new TextEncoder().encode(data) : data; },
  async remove(rel) { delete files[rel]; }, async replace(a, b) { files[b] = files[a]; delete files[a]; } }; return d; };
const server = (pk, behave) => { const hits = {}; const fetchFn = async (url) => { const k = url.replace("http://x/", ""); hits[k] = (hits[k] || 0) + 1;
  const b = behave ? behave(k, hits[k]) : "ok"; if (b === "drop") throw new TypeError("network"); if (typeof b === "number") return { ok: false, status: b };
  const i = pk.pkg.pieces.findIndex(p => p.file === k); let body = pk.ps[i]; if (b === "corrupt") { body = body.slice(); body[5] ^= 255; }
  return { ok: true, status: 200, arrayBuffer: async () => body.buffer.slice(body.byteOffset, body.byteOffset + body.length) }; }; return { hits, fetchFn }; };
"""


def test_a_package_is_installed_with_its_sidecar():
    r = run(SETUP + """
const pk = mk(7, "2026.03"), dir = dirMem(), sv = server(pk), ev = [];
await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", onProgress: e => ev.push(e.piece), fetchFn: sv.fetchFn });
const side = JSON.parse(new TextDecoder().decode(dir.files[".mzlab/massbank-pos.mzlib.pkg.json"]));
return { same: hex(dir.files["massbank-pos.mzlib"]) === pk.pkg.sha256, ev, side, keys: Object.keys(dir.files).sort() };""")
    assert r["same"] and r["ev"] == [0, 1, 2, 3] and r["keys"] == [".mzlab/massbank-pos.mzlib.pkg.json", "massbank-pos.mzlib"]
    assert r["side"]["version"] == "2026.03" and r["side"]["size"] == 2500 and r["side"]["info"] == {"n": 7, "pos": 7, "neg": 0, "dropped": 0, "peaks": 70, "date": 5}


def test_a_corrupt_piece_is_fetched_again_and_one_that_stays_corrupt_fails():
    r = run(SETUP + """
const pk = mk(7, "1"), dir = dirMem(), sv = server(pk, (k, n) => (k.endsWith("001.bin") && n === 1 ? "corrupt" : "ok"));
await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: sv.fetchFn });
const again = sv.hits["massbank-pos/001.bin"];
const dir2 = dirMem(), sv2 = server(pk, k => (k.endsWith("002.bin") ? "corrupt" : "ok")); let e2 = null;
try { await S.downloadPackage({ dir: dir2, pkg: pk.pkg, base: "http://x/", fetchFn: sv2.fetchFn }); } catch (e) { e2 = [e.key, e.params.what]; }
return { again, installed: !!dir.files["massbank-pos.mzlib"], e2, installed2: !!dir2.files["massbank-pos.mzlib"], tries: sv2.hits["massbank-pos/002.bin"] };""")
    assert r["again"] == 2 and r["installed"] and r["e2"] == ["lib.dl.err.hash", "massbank-pos/002.bin"] and not r["installed2"] and r["tries"] == 2


def test_an_interruption_is_resumed_from_the_first_missing_piece():
    r = run(SETUP + """
const pk = mk(7, "1"), dir = dirMem(); let up = false;
const sv = server(pk, k => (k.endsWith("002.bin") && !up ? "drop" : "ok")); let e1 = null;
try { await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: sv.fetchFn }); } catch (e) { e1 = e.key; }
const kept = Object.keys(dir.files).sort(); up = true;
await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: sv.fetchFn });
return { e1, kept, hits: sv.hits, installed: hex(dir.files["massbank-pos.mzlib"]) === pk.pkg.sha256, left: Object.keys(dir.files).sort() };""")
    assert r["e1"] == "lib.dl.err.offline" and r["kept"] == [".mzlab/massbank-pos.000.piece", ".mzlab/massbank-pos.001.piece"]
    assert r["hits"]["massbank-pos/000.bin"] == 1 and r["hits"]["massbank-pos/001.bin"] == 1 and r["hits"]["massbank-pos/002.bin"] == 6
    assert r["installed"] and r["left"] == [".mzlab/massbank-pos.mzlib.pkg.json", "massbank-pos.mzlib"]


def test_a_damaged_piece_already_in_the_folder_is_fetched_again_and_a_status_is_an_error():
    r = run(SETUP + """
const pk = mk(7, "1"), dir = dirMem(), sv = server(pk);
dir.files[".mzlab/massbank-pos.000.piece"] = new Uint8Array(1000);                   // right size, wrong bytes
await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: sv.fetchFn });
const sv3 = server(pk, () => 503); let e3 = null; try { await S.downloadPackage({ dir: dirMem(), pkg: pk.pkg, base: "http://x/", fetchFn: sv3.fetchFn }); } catch (e) { e3 = [e.key, e.params.status]; }
return { hits: sv.hits["massbank-pos/000.bin"], e3 };""")
    assert r["hits"] == 1 and r["e3"] == ["lib.dl.err.http", 503]


def test_the_old_file_stays_until_the_new_one_is_verified():
    r = run(SETUP + """
const dir = dirMem(), old = mk(1, "1"), nw = mk(9, "2");
await S.downloadPackage({ dir, pkg: old.pkg, base: "http://x/", fetchFn: server(old).fetchFn });
const before = hex(dir.files["massbank-pos.mzlib"]);
const wrong = { ...nw.pkg, sha256: "0".repeat(64) }; let e = null;
try { await S.downloadPackage({ dir, pkg: wrong, base: "http://x/", fetchFn: server(nw).fetchFn }); } catch (x) { e = x.key; }
const kept = hex(dir.files["massbank-pos.mzlib"]) === before, leftover = Object.keys(dir.files).filter(k => /\\.(new|piece)$/.test(k));
let replaced = 0; await S.downloadPackage({ dir, pkg: nw.pkg, base: "http://x/", fetchFn: server(nw).fetchFn, beforeReplace: async () => { replaced++; } });
return { e, kept, leftover, replaced, now: hex(dir.files["massbank-pos.mzlib"]) === nw.pkg.sha256, ver: JSON.parse(new TextDecoder().decode(dir.files[".mzlab/massbank-pos.mzlib.pkg.json"])).version };""")
    assert r["e"] == "lib.dl.err.hash" and r["kept"] and r["leftover"] == [] and r["replaced"] == 1 and r["now"] and r["ver"] == "2"


def test_a_cancel_stops_between_pieces_and_a_newer_reader_is_refused():
    r = run(SETUP + """
const pk = mk(7, "1"), dir = dirMem(), ac = new AbortController(); let e = null;
try { await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", signal: ac.signal, fetchFn: server(pk).fetchFn, onProgress: p => { if (p.piece === 1) ac.abort(); } }); } catch (x) { e = x.key; }
let v = null; try { await S.downloadPackage({ dir: dirMem(), pkg: { ...pk.pkg, reader_min: 9 }, base: "http://x/", fetchFn: server(pk).fetchFn }); } catch (x) { v = x.key; }
return { e, installed: !!dir.files["massbank-pos.mzlib"], pieces: Object.keys(dir.files).length, v };""")
    assert r["e"] == "lib.dl.err.cancelled" and not r["installed"] and r["pieces"] == 1 and r["v"] == "lib.dl.err.version"


def test_the_catalog_is_checked_and_the_state_of_an_entry():
    r = run(SETUP + """
const pk = mk(7, "2"), good = JSON.stringify({ format: "libraries/2", libraries: [pk.pkg], external: [{ id: "gnps-cc0", url: "https://external.gnps2.org/x.mgf" }] });
const bad = [{ format: "libraries/9", libraries: [] }, { format: "libraries/2", libraries: [{ ...pk.pkg, id: "../x" }] }, { format: "libraries/2", libraries: [{ ...pk.pkg, size: 3 }] },
  { format: "libraries/2", libraries: [{ ...pk.pkg, pieces: [{ ...pk.pkg.pieces[0], file: "b/../../x" }, ...pk.pkg.pieces.slice(1)] }] }, { format: "libraries/2", libraries: [], external: [{ id: "a", url: "http://insecure/x" }] }].map(c => { try { S.parseCatalog(JSON.stringify(c)); return null; } catch (e) { return e.key; } });
let notJson = null; try { S.parseCatalog("<html>"); } catch (e) { notJson = e.key; }
const v = (stato, versione) => [{ tipo: "pacchetto", nome: "massbank-pos.mzlib", stato, versione }];
return { ok: S.parseCatalog(good).libraries.length, bad, notJson, st: [S.stateOf(pk.pkg, []), S.stateOf(pk.pkg, v("pronta", "2")), S.stateOf(pk.pkg, v("pronta", "1")), S.stateOf(pk.pkg, v("aggiornamento", "1")), S.stateOf(pk.pkg, v("danneggiata", "2")), S.stateOf(pk.pkg, v("pronta", undefined))] };""")
    assert r["ok"] == 1 and set(r["bad"]) == {"lib.dl.err.catalog"} and len(r["bad"]) == 5 and r["notJson"] == "lib.dl.err.catalog"
    assert r["st"] == ["new", "installed", "update", "update", "damaged", "local"]


def test_the_catalog_is_accepted_with_its_sources_and_defaults_them_to_empty():
    r = run(SETUP + """
const pk = mk(7, "2"), v2 = S.parseCatalog(JSON.stringify({ format: "libraries/2", libraries: [pk.pkg], sources: [{ id: "massbank-pos", mode: "site" }] })), none = S.parseCatalog(JSON.stringify({ format: "libraries/2", libraries: [] }));
return { sources: v2.sources.length, none: none.sources.length };""")
    assert r == {"sources": 1, "none": 0}


def test_a_slim_package_is_completed_before_the_swap_and_recorded_as_the_full_file():
    r = run(SETUP + """
const pk = mk(7, "2026.12"), dir = dirMem(), sv = server(pk), ev = [];
// the engine of the page is replaced by a function that appends 500 bytes: the catalog names the file it must give
const done = new Uint8Array(3000); done.set(pk.w, 0); done.fill(9, 2500);
pk.pkg.index = "rebuild"; pk.pkg.reader_min = 3; pk.pkg.full = { size: 3000, sha256: hex(done) };
const complete = async (d, rel, p) => { const b = new Uint8Array(await (await d.file(rel)).arrayBuffer()), o = new Uint8Array(3000); o.set(b, 0); o.fill(9, 2500); await d.write(rel, o); };
await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", onProgress: e => ev.push(e.phase || e.piece), fetchFn: sv.fetchFn, complete });
const side = JSON.parse(new TextDecoder().decode(dir.files[".mzlab/massbank-pos.mzlib.pkg.json"]));
// a completion that gives something else: nothing is installed
const dir2 = dirMem(), sv2 = server(pk); let e2 = null;
try { await S.downloadPackage({ dir: dir2, pkg: pk.pkg, base: "http://x/", fetchFn: sv2.fetchFn, complete: async (d, rel) => { await d.write(rel, new Uint8Array(3000)); } }); } catch (e) { e2 = [e.key, e.params.what]; }
// no engine: a slim package cannot be installed
const dir3 = dirMem(), sv3 = server(pk); let e3 = null;
try { await S.downloadPackage({ dir: dir3, pkg: pk.pkg, base: "http://x/", fetchFn: sv3.fetchFn }); } catch (e) { e3 = e.key; }
// Cancel pressed while the index is built: nothing is installed, the staged file goes and the verified pieces stay for a retry
const dir4 = dirMem(), sv4 = server(pk), ac = new AbortController(); let e4 = null;
try { await S.downloadPackage({ dir: dir4, pkg: pk.pkg, base: "http://x/", fetchFn: sv4.fetchFn, signal: ac.signal, complete: async (d, rel, p) => { ac.abort(); await complete(d, rel, p); } }); } catch (e) { e4 = e.key; }
// the catalog of the page: the state of the installed file goes by `full`
const cat = { format: "libraries/2", libraries: [pk.pkg] }, voci = (await CARTELLA.scan(dir, cat)).voci || (await CARTELLA.scan(dir, cat));
return { ev, same: hex(dir.files["massbank-pos.mzlib"]) === pk.pkg.full.sha256, side: [side.sha256 === pk.pkg.full.sha256, side.size], e2, left2: Object.keys(dir2.files).sort(), e3, left3: Object.keys(dir3.files).filter(k => !k.endsWith(".piece")), e4, left4: Object.keys(dir4.files).sort(),
  state: (Array.isArray(voci) ? voci : voci.voci).map(v => v.stato) };""")
    assert r["ev"][-1] == "index" and r["same"] and r["side"] == [True, 3000]
    assert r["e2"] == ["lib.dl.err.hash", "massbank-pos index"] and not [k for k in r["left2"] if not k.endswith(".piece")]
    assert r["e3"] == "lib.err.needWasm" and r["left3"] == []
    assert r["e4"] == "lib.dl.err.cancelled" and r["left4"] and all(k.endswith(".piece") for k in r["left4"]), r["left4"]
    assert r["state"] == ["pronta"], r["state"]


def test_the_catalog_check_refuses_a_slim_entry_without_its_full_file():
    r = run(SETUP + """
const pk = mk(7, "1"); const bad = (x) => { try { S.parseCatalog(JSON.stringify({ format: "libraries/2", libraries: [{ ...pk.pkg, ...x }] })); return null; } catch (e) { return e.key; } };
return { noFull: bad({ index: "rebuild" }), badKind: bad({ index: "other", full: { size: 3, sha256: "a".repeat(64) } }), badSha: bad({ index: "rebuild", full: { size: 3, sha256: "zz" } }), ok: bad({ index: "rebuild", full: { size: 3, sha256: "a".repeat(64) } }) };""")
    assert r == {"noFull": "lib.dl.err.catalog", "badKind": "lib.dl.err.catalog", "badSha": "lib.dl.err.catalog", "ok": None}


def test_a_package_imported_by_hand_is_completed_and_a_complete_one_is_accepted():
    r = run(SETUP + """
const mkWasm = added => ({ complete_index: () => JSON.stringify({ added }) });
const memFile = () => { let b = new Uint8Array(0); return { write(o, u) { const n = new Uint8Array(Math.max(b.length, o + u.length)); n.set(b); n.set(u, o); b = n; }, read() { return 0; }, blob() { return new Blob([b]); }, async close() {} }; };
const cfg = w => ({ wasm: async () => w, needWasm: () => new Error("no"), probeOpfs: async () => false, openSyncFile: async () => { throw new Error("no"); }, memFile, root: async () => { throw new Error("no"); } }), make = w => S.engine.make(cfg(w));
const dir = dirMem(); await dir.write("x.tmp", new Uint8Array([1, 2, 3]));
let lenient = null, strict = null;
await S.engine.importer(cfg(mkWasm(false)))(dir, "x", new Blob([new Uint8Array([1, 2, 3])]), w => Object.assign(new Error(w), { key: "lib.err.corrupt" }));
lenient = dir.files["x"] && dir.files["x"].length === 3 ? "ok" : "no";
try { await make(mkWasm(false))(dir, "x.tmp", { id: "p" }); strict = "ok"; } catch (e) { strict = e.key; }
return { lenient, strict, size: dir.files["x.tmp"].length, left: Object.keys(dir.files).filter(k => k.endsWith(".import.tmp")).length };
""")
    assert r == {"lenient": "ok", "strict": "lib.err.corrupt", "size": 3, "left": 0}


def test_a_cancel_during_the_index_keeps_the_pieces_and_the_installed_library():
    r = run(SETUP + """
const pk = mk(7, "2026.12"), dir = dirMem(), sv = server(pk), ac = new AbortController();
const done = new Uint8Array(3000); done.set(pk.w, 0); done.fill(9, 2500);
pk.pkg.index = "rebuild"; pk.pkg.reader_min = 3; pk.pkg.full = { size: 3000, sha256: hex(done) };
await dir.write("massbank-pos.mzlib", new Uint8Array([1, 2, 3]));
let key = null;
try { await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: sv.fetchFn, signal: ac.signal, complete: async (d, rel) => { ac.abort(); await d.write(rel, done); } }); } catch (e) { key = e.key; }
return { key, installed: Array.from(dir.files["massbank-pos.mzlib"]), pieces: Object.keys(dir.files).filter(k => k.endsWith(".piece")).length, assembled: !!dir.files[".mzlab/massbank-pos.new"] };
""")
    assert r["key"] == "lib.dl.err.cancelled" and r["installed"] == [1, 2, 3] and r["pieces"] == 3 and r["assembled"] is False, r


# the weekly update (LIB-UPDATE-AUTO): same cases as crates/mzlab-desktop/tests/download_auto.rs
AUTO = SETUP + """
const NOW = 1.8e12, DAY = 864e5, st = (dir) => JSON.parse(new TextDecoder().decode(dir.files[".mzlab/autoupdate.json"]));
const have = async (dir, pk, ver) => { await S.downloadPackage({ dir, pkg: pk.pkg, base: "http://x/", fetchFn: server(pk).fetchFn }); };
let HITS = 0; const catalog = (...pks) => async () => { HITS++; return { format: "libraries/2", libraries: pks.map(p => p.pkg) }; };
"""


def test_one_check_a_week_names_only_the_installed_packages_that_changed():
    r = run(AUTO + """
const v1 = mk(1, "1"), v2 = mk(9, "2"), dir = dirMem(); await have(dir, v1);
const other = mk(3, "1"); other.pkg.id = "gnps-pos";
const c = catalog(v2, { pkg: other.pkg });
const p1 = await S.auto.plan(dir, c, NOW, S.READER), s1 = st(dir);
const p2 = await S.auto.plan(dir, c, NOW + DAY, S.READER), p3 = await S.auto.plan(dir, c, NOW + 6 * DAY, S.READER), hitsInside = HITS;
const p4 = await S.auto.plan(dir, c, NOW + 7 * DAY, S.READER);
await have(dir, v2);
const p5 = await S.auto.plan(dir, c, NOW + 14 * DAY, S.READER);
return { p1, s1, p2: p2.skipped, p3: p3.skipped, hitsInside, p4: p4.ids, p5, hits: HITS };""")
    assert r["p1"]["ids"] == ["massbank-pos"] and r["p1"]["skipped"] == "" and r["s1"] == {"v": 2, "checked": 1.8e12}
    assert (r["p2"], r["p3"], r["hitsInside"]) == ("recent", "recent", 1)
    assert r["p4"] == ["massbank-pos"] and r["p5"]["ids"] == [] and r["p5"]["skipped"] == "" and r["hits"] == 3


def test_an_empty_folder_and_a_dead_connection_make_no_catalog_request_or_use_up_the_week():
    r = run(AUTO + """
const v1 = mk(1, "1"), v2 = mk(9, "2"), dir = dirMem(), c = catalog(v2);
const none = await S.auto.plan(dir, c, NOW, S.READER), noneFile = !!dir.files[".mzlab/autoupdate.json"], hitsNone = HITS;
await have(dir, v1);
const down = async () => { throw Object.assign(new Error("offline"), { key: "lib.dl.err.offline" }); };
const offline = await S.auto.plan(dir, down, NOW, S.READER), checkedAfterOffline = dir.files[".mzlab/autoupdate.json"] ? st(dir).checked : 0;
const broken = async () => { throw Object.assign(new Error("http"), { key: "lib.dl.err.http" }); };
const bad = await S.auto.plan(dir, broken, NOW, S.READER);
return { none: none.skipped, noneFile, hitsNone, offline: offline.skipped, checkedAfterOffline, bad: [bad.skipped, bad.ids], checked: st(dir).checked };""")
    assert r["none"] == "none" and not r["noneFile"] and r["hitsNone"] == 0
    assert (r["offline"], r["checkedAfterOffline"]) == ("offline", 0) and r["bad"] == ["error", []] and r["checked"] == 1.8e12


def test_an_off_switch_saved_by_an_earlier_version_is_ignored_and_not_saved_again():
    r = run(AUTO + """
const v1 = mk(1, "1"), v2 = mk(9, "2"), dir = dirMem(); await have(dir, v1);
dir.files[".mzlab/autoupdate.json"] = new TextEncoder().encode(JSON.stringify({ v: 1, on: false, checked: 5 }));
const before = await S.auto.readState(dir), p = await S.auto.plan(dir, catalog(v2), NOW, S.READER);
return { before, p, saved: st(dir), noSwitch: typeof S.auto.setOn, command: typeof S.auto.commands({ FOLD: {}, setFolder() {}, catalogCmd() {}, reader: 1 }).autoset };""")
    assert r["before"] == {"checked": 5} and r["p"]["ids"] == ["massbank-pos"] and r["p"]["skipped"] == ""
    assert r["saved"] == {"v": 2, "checked": 1.8e12} and "on" not in r["p"]
    assert (r["noSwitch"], r["command"]) == ("undefined", "undefined")


def test_the_update_asks_only_the_site_the_page_came_from():
    r = run(AUTO + """
const v1 = mk(1, "1"), v2 = mk(9, "2"), dir = dirMem(); await have(dir, v1);
const urls = [], srv = server(v2);
const spy = async (u, o) => { urls.push(String(u)); return srv.fetchFn(u, o); };
const p = await S.auto.plan(dir, async () => ({ format: "libraries/2", libraries: [v2.pkg], external: [{ id: "x", url: "https://elsewhere.example/x.msp" }] }), NOW, S.READER);
await S.downloadPackage({ dir, pkg: v2.pkg, base: "http://x/", fetchFn: spy });
return { ids: p.ids, urls };""")
    assert r["ids"] == ["massbank-pos"] and r["urls"] and all(u.startswith("http://x/") for u in r["urls"])


def test_a_failed_update_keeps_the_old_file_and_is_not_tried_again_inside_the_week():
    r = run(AUTO + """
const v1 = mk(1, "1"), v2 = mk(9, "2"), dir = dirMem(); await have(dir, v1);
const before = hex(dir.files["massbank-pos.mzlib"]);
const plan = await S.auto.plan(dir, catalog(v2), NOW, S.READER);
let e = null; try { await S.downloadPackage({ dir, pkg: v2.pkg, base: "http://x/", fetchFn: server(v2, k => (k.endsWith("001.bin") ? "drop" : "ok")).fetchFn }); } catch (x) { e = x.key; }
const again = await S.auto.plan(dir, catalog(v2), NOW + DAY, S.READER);
return { ids: plan.ids, e, kept: hex(dir.files["massbank-pos.mzlib"]) === before, again: again.skipped };""")
    assert r["ids"] == ["massbank-pos"] and r["e"] == "lib.dl.err.offline" and r["kept"] and r["again"] == "recent"


def test_leftovers_older_than_a_week_are_swept_and_nothing_else():
    r = run(AUTO + """
const dir = dirMem(), age = { "a.000.piece": 8, "a.new": 8, "b.mgf.part": 8, "c.msp.import.tmp": 8, "a.001.piece": 2, "a.mzlib": 30, "a.mzlib.pkg.json": 30, "autoupdate.json": 30 };
for (const k of Object.keys(age)) dir.files[".mzlab/" + k] = new Uint8Array(1);
dir.list = async () => Object.keys(age).map(k => ({ name: k, size: 1, mtime: NOW - age[k] * DAY }));
const n = await S.auto.sweep(dir, NOW);
return { n, left: Object.keys(dir.files).map(k => k.slice(7)).sort() };""")
    assert r["n"] == 4 and r["left"] == ["a.001.piece", "a.mzlib", "a.mzlib.pkg.json", "autoupdate.json"]


def test_wire_slim_and_full_have_separate_checks_and_resume_after_restore_error():
    r = run(SETUP + """
const pk = mk(7, "1"), dir = dirMem(), pkg = pk.pkg, data = new Uint8Array([5,6,7]), full = mk(9,"2").w;
pkg.index = "rebuild"; pkg.full = {size:full.length,sha256:hex(full)};
const piece = {file:pkg.id+"/zstd/000.bin", size:data.length, sha256:hex(data)};
pkg.transport = {format:"mzlt/1", size:piece.size, sha256:piece.sha256, pieces:[piece]};
const parse = () => S.parseCatalog(JSON.stringify({format:"libraries/2",libraries:[pkg]}));
parse(); piece.file = "other/zstd/000.bin";
try { parse(); return false; } catch(e) { if(e.key !== "lib.dl.err.catalog") return false; }
piece.file = pkg.id+"/zstd/000.bin";
const sv = server({pkg:pkg.transport,ps:[data]}), totals = [], final = pkg.id+".mzlib";
const opts = {dir,pkg,base:"http://x/", fetchFn:sv.fetchFn,onProgress:p=>totals.push(p.total),complete:(d,k)=>d.write(k,full)};
await dir.write(final, data);
try { await S.downloadPackage({...opts,restore:()=>{throw new Error("quota")}}); return false; } catch(e) { if(e.message!=="quota") return false; }
if(hex(dir.files[final])!==hex(data)) return false;
await S.downloadPackage({...opts,restore:(d,k)=>d.write(k,pk.w)});
if(sv.hits[piece.file]!==1 || !totals.every(n=>n===3)) return false;
try { await S.downloadPackage({...opts,restore:(d,k)=>d.write(k,full)}); return false; } catch(e) { if(e.key!=="lib.dl.err.hash") return false; }
if(hex(dir.files[final])!==hex(full)) return false;
await S.downloadPackage({...opts, fetchFn:server(pk).fetchFn});
return hex(dir.files[final])===hex(full);""")
    assert r


def test_the_open_files_count_every_ms2_scan_also_without_a_precursor():
    module = (WEB / "libreria-pick.js").read_text(encoding="utf-8")
    script = """
const run = {file:"mse.mzML",k:0,polarity:"negative",kind:"full"}, survey = {file:"ms1.mzML",k:1,polarity:"positive",kind:"full"};
globalThis.E = {files:[run, survey, {...run, gone:true}]};
globalThis.window = {DDA:{ms2Item: f => f === run ? {k:0,kind:"ms2",ms2:40} : null, get: async () => ({sid:[]})}};
console.log(JSON.stringify(await countsOf()));"""
    data = json.loads(subprocess.check_output(["node", "--input-type=module", "-e", module + script]))
    assert data == {"files": 2, "pos": 0, "neg": 40, "unknown": 0, "gc_ei": False}


def test_explicit_coverage_excludes_pseudo_ei_repeats_and_installed_groups():
    module = (WEB / "libreria-pick.js").read_text(encoding="utf-8")
    script = """
const p = (id, polarity, profile) => ({id, polarity, profile, kind:"experimental", spectra:7, size:9, full:{size:20},transport:{format:"mzlt/1",size:5}});
const avail = {cat:{libraries:[p("mzlab-pos",1),p("mzlab-neg",-1),p("mzlab-ei",1),p("msnlib-best-pos",1,"best"),p("mzlab-mona",0),
  p("mzlab-expanded-pos",1,"expanded"),p("msnlib-single-pos",1,"single"),p("msnlib-pseudo-pos",1,"pseudo"),p("msnlib-best-neg",-1,"best")]},
  avail:[{id:"msnlib-best-pos",stato:"local"},{id:"msnlib-single-pos",stato:"installed"},{id:"mzlab-neg",stato:"update"}]};
console.log(JSON.stringify([1,-1,0].map(pol=>{
  const r=coveragePlan(avail,pol);
  return [r.todo.map(p=>p.id),r.slots,r.bytes,r.disk,r.spectra];
})));"""
    code = module + script
    data = json.loads(subprocess.check_output(["node", "--input-type=module", "-e", code]))
    assert data == [[["mzlab-expanded-pos"], 1, 5, 20, 7], [["mzlab-neg", "msnlib-best-neg"], 1, 10, 40, 14],
                    [["mzlab-neg", "mzlab-mona", "mzlab-expanded-pos", "msnlib-best-neg"], 3, 20, 80, 28]]


# Mock the decoder and indexer to isolate selection, verification and offline retry in the worker.
WIRE = SETUP + """
const assert = require("node:assert/strict"), dir = dirMem(), base = "http://x/";
const old = mk(1,"1"), slim = mk(2,"2"), full = mk(3,"2").w, id = slim.pkg.id;
const final = id+".mzlib", side = ".mzlab/"+final+".pkg.json", tmp = ".mzlab/"+id+".new";
const ps = [new Uint8Array([5,6]), new Uint8Array([7,8]), new Uint8Array([9,10])];
const wire = new Uint8Array(ps.flatMap(p=>[...p]));
const pieces = ps.map((p,i)=>({file:id+"/zstd/00"+i+".bin",size:p.length,sha256:hex(p)}));
const transport = {format:"mzlt/1",size:wire.length,sha256:hex(wire),pieces};
const entry = {...slim.pkg,index:"rebuild",full:{size:full.length,sha256:hex(full)},transport};
const parse = () => S.parseCatalog(JSON.stringify({format:"libraries/2",libraries:[entry]})).libraries[0];
const complete = async (d,k) => { assert.equal(hex(d.files[k]),slim.pkg.sha256); await d.write(k,full); };
const restore = async (d,k) => { assert.equal(hex(d.files[k]),hex(wire)); await d.write(k,slim.w); };
await S.downloadPackage({dir,base,pkg:old.pkg,fetchFn:server(old).fetchFn});
const oldSide = hex(dir.files[side]);
function unchanged() {
  assert.equal(hex(dir.files[final]),old.pkg.sha256);
  assert.equal(hex(dir.files[side]),oldSide);
  assert.ok(!dir.files[tmp]);
}
"""


def test_wire_revalidates_stale_pieces_and_retries_without_network_after_cancellation():
    hits = run(WIRE + """
const opts = {dir,base,pkg:parse(),complete,restore};
const first = server({pkg:transport,ps}, k => k===pieces[2].file ? "drop" : "ok");
await assert.rejects(S.downloadPackage({...opts,fetchFn:first.fetchFn}),{key:"lib.dl.err.offline"});
unchanged();
assert.deepEqual(dir.files[S.pieceRel(id,0)],ps[0]);
assert.deepEqual(dir.files[S.pieceRel(id,1)],ps[1]);
// A same-size piece left by a different version must be replaced, but the verified neighbour stays.
await dir.write(S.pieceRel(id,1),new Uint8Array([7,9]));
const retry = server({pkg:transport,ps}), cancel = new AbortController();
await assert.rejects(S.downloadPackage({...opts,fetchFn:retry.fetchFn,signal:cancel.signal,
  restore:async (d,k)=>{await restore(d,k); cancel.abort();}}),{key:"lib.dl.err.cancelled"});
unchanged();
await S.downloadPackage({...opts,fetchFn:async ()=>assert.fail("unexpected network on offline retry")});
assert.equal(hex(dir.files[final]),hex(full));
const saved = JSON.parse(new TextDecoder().decode(dir.files[side]));
assert.equal(saved.version,entry.version);
assert.equal(saved.sha256,hex(full));
assert.deepEqual(Object.keys(dir.files).sort(),[side,final]);
return retry.hits;""")
    assert hits == {"massbank-pos/zstd/001.bin": 1, "massbank-pos/zstd/002.bin": 1}


def test_unknown_transport_uses_only_the_original_slim_manifest():
    result = run(WIRE + """
transport.format = "mzlt/2";
const sv = server(slim), totals = [];
await S.downloadPackage({dir,base,pkg:parse(),complete,fetchFn:sv.fetchFn,
  restore:()=>assert.fail("unknown decoder"),onProgress:p=>totals.push(p.total)});
assert.equal(hex(dir.files[final]),hex(full));
assert.ok(totals.length && totals.every(n=>n===slim.pkg.size));
return sv.hits;""")
    assert result == {f"massbank-pos/{i:03}.bin": 1 for i in range(3)}


def test_transport_digest_failure_stops_before_restore_and_preserves_old_install():
    result = run(WIRE + """
transport.sha256 = "0".repeat(64);
const sv = server({pkg:transport,ps});
await assert.rejects(S.downloadPackage({dir,base,pkg:parse(),fetchFn:sv.fetchFn,complete,
  restore:()=>assert.fail("unverified transport")}),{key:"lib.dl.err.hash"});
unchanged();
return Object.keys(dir.files).sort();""")
    assert result == [".mzlab/massbank-pos.mzlib.pkg.json", "massbank-pos.mzlib"]


def test_manual_package_selection_counts_updates_and_excludes_other_kinds():
    module = (WEB / "libreria-pick.js").read_text(encoding="utf-8")
    script = """
const pack = (id, polarity, kind) => ({id, polarity, kind, size:12, full:{size:31},
    spectra:8, transport:{format:"mzlt/1",size:5}});
const avail = {cat:{libraries:[pack("mzlab-pos",1), pack("mzlab-neg",-1),
  pack("mzlab-mona",0), pack("mzlab-ei",1,"ei"), pack("pred",1,"predicted")]},
  avail:[{id:"mzlab-neg",stato:"update"},{id:"mzlab-mona",stato:"installed"}]};
const ids = new Set(avail.cat.libraries.map(p=>p.id));
console.log(JSON.stringify([ids,new Set(["mzlab-neg"]),new Set()].map(sel=>{
  const r = coveragePlan(avail,0,sel);
  return [r.todo.map(p=>p.id),r.slots,r.bytes,r.disk,r.spectra];
})));"""
    data = json.loads(subprocess.check_output(["node", "--input-type=module", "-e", module + script]))
    assert data == [[["mzlab-pos", "mzlab-neg"], 1, 10, 62, 16],
                    [["mzlab-neg"], 0, 5, 31, 8], [[], 0, 0, 0, 0]]


# Storage that fills up: `full(rel)` says which write of the folder fails, as the browser does it (a first write leaves an empty file).
FULL = SETUP + """
const assert = require("node:assert/strict"), final = "massbank-pos.mzlib", side = ".mzlab/"+final+".pkg.json";
const old = mk(1,"1"), nw = mk(9,"2"), dir = dirMem(); let full = () => false; const write = dir.write;
dir.write = async (rel, data) => { if (full(rel)) { dir.files[rel] = dir.files[rel] || new Uint8Array(0); throw Object.assign(new Error("full"), {name:"QuotaExceededError"}); } return write(rel, data); };
const get = (pk, fetchFn) => S.downloadPackage({dir,pkg:pk.pkg,base:"http://x/",fetchFn: fetchFn || server(pk).fetchFn});
const pair = pk => { const s = JSON.parse(new TextDecoder().decode(dir.files[side])); assert.equal(hex(dir.files[final]),pk.pkg.sha256); assert.equal(s.sha256,pk.pkg.sha256); assert.equal(s.version,pk.pkg.version); };
"""


def test_storage_full_at_the_record_keeps_the_old_pair_and_the_retry_needs_no_network():
    r = run(FULL + """
await get(old); full = rel => rel.includes(".pkg.json");
await assert.rejects(get(nw),{name:"QuotaExceededError"}); pair(old);
const left = Object.keys(dir.files).filter(k=>/\\.new$/.test(k)); full = () => false;
await get(nw, async () => assert.fail("network on a retry")); pair(nw);
return [left, Object.keys(dir.files).sort()];""")
    assert r == [[], [".mzlab/massbank-pos.mzlib.pkg.json", "massbank-pos.mzlib"]]


def test_a_record_that_cannot_take_its_place_does_not_stay_beside_the_new_library():
    r = run(FULL + """
await get(old); const replace = dir.replace;
dir.replace = async (a, b) => { if (b === side) throw new Error("full"); return replace(a, b); };
await get(nw); pair(nw);                                              // written again once the old one has made room
full = rel => rel === side; await assert.rejects(get(old));
assert.equal(hex(dir.files[final]),old.pkg.sha256); if (!dir.files[side]?.length) delete dir.files[side];
return (await CARTELLA.scan(dir, null)).voci.map(v=>v.stato);""")
    assert r == ["pronta"]


def test_storage_full_during_a_scan_hides_no_library():
    r = run(FULL + """
await get(old); full = () => true;                                    // the date of the listing (1) is not the one of the record (5)
return (await CARTELLA.scan(dir, null)).voci.map(v=>[v.nome,v.stato]);""")
    assert r == [["massbank-pos.mzlib", "pronta"]]
