"""Archive of the browser (mzlab/web/archivio.js, pulizia.js) run by node with fake Web Locks and storage: one writer per file with a wait of 2 s that ends in an error with a key,
room checked before a big write (error.quota), persist() asked once by the page (a worker has none), the other tabs told through BroadcastChannel, the automatic cleaning."""
import json
import subprocess
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"

PRELUDE = f"""
globalThis.self = globalThis;
const nav = o => Object.defineProperty(globalThis, "navigator", {{ value: o, configurable: true }});
import * as A from {(WEB / "archivio.js").as_uri()!r};
import {{ limpia, HOUR, WEEK }} from {(WEB / "pulizia.js").as_uri()!r};
const out = async f => {{ const keep = setInterval(() => {{}}, 100); console.log(JSON.stringify(await f())); clearInterval(keep); process.exit(0); }};  // AbortSignal.timeout does not keep node alive
"""


def run(body):
    r = subprocess.run(["node", "--input-type=module", "-e", PRELUDE + body], capture_output=True, encoding="utf-8")
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout.strip().splitlines()[-1])


def test_a_file_held_by_another_tab_for_more_than_two_seconds_is_an_error_with_a_key():
    got = run("""
  let held = null;
  nav({ locks: { request: (key, opt, fn) => new Promise((ok, no) => {
    if (key.endsWith("busy")) { opt.signal.addEventListener("abort", () => no(opt.signal.reason)); return; }
    Promise.resolve(fn()).then(ok, no); }) } });
  await out(async () => {
    const ok = await A.locked("files", "free", async () => 7);
    let err = null; const t0 = Date.now();
    try { await A.locked("files", "busy", async () => 1); } catch (e) { err = JSON.parse(e); }
    return [ok, err, Date.now() - t0 >= 1900];
  });""")
    assert got == [7, {"error_key": "error.fileInUse", "params": {"file": "busy"}}, True]


def test_the_wait_still_ends_in_the_error_key_where_abort_signal_timeout_is_missing():
    got = run("""
  delete AbortSignal.timeout;
  nav({ locks: { request: (key, opt) => new Promise((ok, no) => opt.signal.addEventListener("abort", () => no(Object.assign(new Error("a"), { name: "AbortError" })))) } });
  await out(async () => { try { await A.locked("files", "busy", async () => 1); } catch (e) { return JSON.parse(e); } });""")
    assert got == {"error_key": "error.fileInUse", "params": {"file": "busy"}}


def test_room_is_checked_before_a_big_write():
    got = run("""
  nav({ storage: { estimate: async () => ({ usage: 900 << 20, quota: 1000 << 20 }) } });
  await out(async () => {
    await A.ensureRoom(10 << 20);                                  // small: not checked
    let err = null;
    try { await A.ensureRoom(100 << 20); } catch (e) { err = JSON.parse(e); }
    return err;
  });""")
    assert got == {"error_key": "error.quota", "params": {"serve_mb": 180, "libero_mb": 100}}


def test_the_page_asks_to_keep_the_storage_once_per_visit():
    got = run("""
  let asked = 0, answer;
  nav({ storage: { persisted: async () => false, persist: () => { asked++; return new Promise(ok => { answer = ok; }); } } });
  await out(async () => {
    const first = A.persistOnce(), beside = A.persistOnce(true);                 // a big batch while the browser still asks: the same question
    await new Promise(r => setTimeout(r, 20)); const open = asked;
    answer(false); const said = [await first, await beside];
    await A.persistOnce(); const refused = asked;                               // a refusal is not asked again
    const more = A.persistOnce(true); await new Promise(r => setTimeout(r, 20)); answer(true);      // but a batch with no room for it asks
    return [open, said, refused, await more, asked];
  });""")
    assert got == [1, [False, False], 1, True, 2]


def test_a_worker_cannot_ask_and_does_not_try():
    got = run("""
  nav({ storage: { estimate: async () => ({}), persisted: async () => false } });      // StorageManager.persist() exists in windows only
  await out(async () => A.persistOnce());""")
    assert got is False
    assert "persistOnce" not in (WEB / "rust-worker.js").read_text(encoding="utf-8")


def test_the_other_tabs_hear_of_the_changes():
    got = run("""
  const heard = [];
  A.listen(m => heard.push(m));
  const other = new BroadcastChannel("mzlab");
  other.postMessage({ t: "file", ev: "put", kind: "files", name: "a.mzML", size: 5 });
  await out(async () => { await new Promise(r => setTimeout(r, 100)); return heard; });""")
    assert got == [{"t": "file", "ev": "put", "kind": "files", "name": "a.mzML", "size": 5}]


def test_cleaning_removes_old_part_files_and_week_old_orphan_indexes_never_a_source():
    got = run("""
  const now = 100 * 24 * 3600e3, gone = [];
  const lists = {
    files: [{ name: "keep.mzML", size: 1, lastModified: 0 }, { name: "x.mzML.part", size: 1, lastModified: now - 2 * HOUR }, { name: "y.mzML.part", size: 1, lastModified: now - 60e3 }],
    idx: [{ name: "keep.mzML.mzidx", size: 1, lastModified: 0 }, { name: "old.mzML.mzidx", size: 1, lastModified: now - 8 * 24 * 3600e3 }, { name: "new.mzML.mzidx", size: 1, lastModified: now - 3600e3 }],
    feat: [{ name: "s.mzfeat.part", size: 1, lastModified: now - 3 * HOUR }, { name: "s.mzfeat", size: 1, lastModified: 0 }] };
  await out(async () => { const g = await limpia({ list: async k => lists[k], remove: async (k, n) => { gone.push(k + "/" + n); }, manifest: async () => [] }, now); return [g.sort(), gone.sort()]; });""")
    assert got[0] == ["feat/s.mzfeat.part", "files/x.mzML.part", "idx/old.mzML.mzidx"] and got[0] == got[1]


# ---- a fake OPFS (in memory) for the lease, copy and rawSink tests: files are Uint8Arrays, sync handles obey a byte quota and an optional opening delay
FAKE_OPFS = """
const files = new Map(), log = [];
let quotaLeft = Infinity, openDelay = {}, overCount = false;
class FileSystemFileHandle {
  constructor(name) { this.kind = "file"; this.name = name; if (!files.has(name)) files.set(name, new Uint8Array(0)); }
  async getFile() { const u = files.get(this.name); return Object.assign(new Blob([u]), { lastModified: Date.now() }); }
  async createSyncAccessHandle() {
    if (openDelay[this.name]) await new Promise(r => setTimeout(r, openDelay[this.name]));
    const name = this.name;
    return { closed: false,
      read(buf, { at }) { const u = files.get(name); const n = Math.max(0, Math.min(buf.length, u.length - at)); buf.set(u.subarray(at, at + n)); return n; },
      write(data, { at }) { const n = Math.min(data.length, quotaLeft); quotaLeft -= n; const u = files.get(name); const v = new Uint8Array(Math.max(u.length, at + n)); v.set(u); v.set(data.subarray(0, n), at); files.set(name, v); return overCount && n < data.length ? 2 ** 32 - 8 : n; },
      truncate(n) { const u = files.get(name), v = new Uint8Array(n); v.set(u.subarray(0, n)); files.set(name, v); quotaLeft += Math.max(0, u.length - n); }, getSize() { return files.get(name).length; }, flush() {}, close() { this.closed = true; } };
  }
}
class Dir {
  async getDirectoryHandle() { return new Dir(); }
  async getFileHandle(n, o) { if (!files.has(n) && !(o && o.create)) throw Object.assign(new Error("NotFound"), { name: "NotFoundError" }); return new FileSystemFileHandle(n); }
  async removeEntry(n) { quotaLeft += (files.get(n) || []).length; files.delete(n); }
  async *entries() { for (const n of files.keys()) yield [n, new FileSystemFileHandle(n)]; }
}
globalThis.FileSystemFileHandle = FileSystemFileHandle;
nav({ storage: { getDirectory: async () => new Dir(), estimate: async () => ({ usage: 0, quota: 100 << 20 }) } });
"""


def test_a_wake_during_parkall_keeps_the_handles_the_request_will_read():
    got = run(FAKE_OPFS + """
  await out(async () => {
    files.set("a", new Uint8Array([1, 2, 3])); files.set("b", new Uint8Array([4, 5, 6]));
    await A.lease("idx", "a");
    openDelay.b = 30; const opening = A.lease("idx", "b");          // b is still opening when the request ends
    const parking = A.parkAll();                                      // a is closed, then it waits for b
    await new Promise(r => setTimeout(r, 5));
    const waking = A.wake();                                          // the next request arrives meanwhile
    await Promise.all([opening, parking, waking]);
    const buf = new Uint8Array(3);
    return [A.leaseRead("idx", "a", buf, 0), A.leaseRead("idx", "b", buf, 0)];
  });""")
    assert got == [3, 3]


def test_parkall_with_no_wake_still_closes_every_handle():
    got = run(FAKE_OPFS + """
  await out(async () => {
    files.set("a", new Uint8Array([1, 2, 3]));
    await A.lease("idx", "a"); await A.parkAll();
    return A.leaseRead("idx", "a", new Uint8Array(3), 0);
  });""")
    assert got == -1


def test_a_copy_of_the_users_file_does_not_wait_for_the_disk():
    """`putChunks(…, copy)`: no flush, and no truncate of a new file (ext4 writes the whole file at close() after one); everything else is flushed, and an old file is still emptied."""
    got = run(FAKE_OPFS + """
  const P = FileSystemFileHandle.prototype, make = P.createSyncAccessHandle;
  P.createSyncAccessHandle = async function () { const h = await make.call(this), { truncate } = h; h.truncate = n => { log.push("truncate"); truncate(n); }; h.flush = () => log.push("flush"); return h; };
  const put = async (name, copy) => { log.length = 0; const f = await A.putChunks("files", name, 5, () => new Uint8Array(5).fill(7), undefined, copy); return [f.size, ...log]; };
  await out(async () => { files.set("left.new.part", new Uint8Array(9)); files.set("left", new Uint8Array(9)); return [await put("a", true), await put("b"), await put("left", true)]; });""")
    assert got[:2] == [[5], [5, "flush"]]
    assert got[2][:2] == [5, "truncate"]


def test_the_quota_error_of_the_raw_sink_counts_the_block_that_did_not_fit():
    got = run(FAKE_OPFS + """
  const { rawSink } = await import(%r);
  await out(async () => {
    quotaLeft = 2 << 20;
    const s = await rawSink("c.mzML");
    s.write(new Uint8Array(1 << 20));                                  // fits
    let threw = false;
    try { s.write(new Uint8Array(3 << 20)); } catch (_) { threw = true; }   // 1 MiB of it fits, 2 MiB do not
    return [threw, JSON.parse(await s.error())];
  });""" % (WEB / "rust-opfs.js").as_uri())
    assert got[0] is True
    assert got[1] == {"error_key": "error.quotaWrite", "params": {"serve_mb": 4, "scritti_mb": 2, "libero_mb": 100}}


def test_without_opfs_the_mzml_held_in_memory_stops_calmly_past_the_budget():
    """No OPFS (a private window, an old Safari): the pieces are held in memory; past `capMb` the conversion ends in error.memoryBudget, not a killed tab."""
    got = run("""
  nav({ storage: { getDirectory: async () => { throw new Error("SecurityError"); } } });
  const { rawSink } = await import(%r);
  await out(async () => {
    const s = await rawSink("c.mzML", 2), free = await rawSink("d.mzML");
    s.write(new Uint8Array(1 << 20)); free.write(new Uint8Array(3 << 20));
    let threw = false, again = false;
    try { s.write(new Uint8Array(3 << 20)); } catch (_) { threw = true; }      // 4 MiB held > 2 MB
    try { s.write(new Uint8Array(1)); } catch (_) { again = true; }
    await s.abort();
    return [threw, again, JSON.parse(await s.error()), await free.error(), (await free.finish()).parts.length];
  });""" % (WEB / "rust-opfs.js").as_uri())
    assert got[:2] == [True, True]
    assert got[2] == {"error_key": "error.memoryBudget", "params": {"fase": "mzmlInMemory", "stima_mb": 4, "budget_mb": 2, "libero_mb": 2, "eccesso_mb": 2}}
    assert got[3:] == [None, 1]                                                   # capMb 0: no cap, as before


def test_a_refused_write_never_quotes_a_free_space_that_would_have_held_it():
    """A write the browser refuses while estimate() says the file fits (a private window, a full disk) gave «about 17 MB are needed and 3072 MB are left»."""
    got = run("""
  let free = 3072 * 1048576;
  nav({ storage: { estimate: async () => ({ usage: 0, quota: free }) } });
  await out(async () => { const a = JSON.parse(await A.quotaError(17 << 20)); free = 3 << 20; return [a, JSON.parse(await A.quotaError(17 << 20))]; });""")
    assert got == [{"error_key": "error.quotaWrite", "params": {"serve_mb": 17, "scritti_mb": 0, "libero_mb": 3072}},
                   {"error_key": "error.quota", "params": {"serve_mb": 17, "libero_mb": 3}}]


def test_a_refusal_of_the_browser_is_the_quota_error_and_any_other_error_is_left_alone():
    """A file that cannot even be created throws a plain QuotaExceededError (#7197). A large source needs at least its index, a small one its copy and its index."""
    got = run("""Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { storage: { estimate: async () => ({ quota: 5 << 20, usage: 3 << 20 }) } } });
  const full = new DOMException("exceeds its storage quota", "QuotaExceededError"), ask = async (e, n) => { const r = await A.quotaOf(e, n); return r && JSON.parse(r); };
  await out(async () => [await ask(full, 100 << 20), await ask(full, 10 << 20), await ask(full), await ask(new Error("x"), 1), await ask("{}", 1), await ask(null)]);""")
    assert got[0] == {"error_key": "error.quota", "params": {"serve_mb": 80, "libero_mb": 2}}, got
    assert got[1]["params"] == {"serve_mb": 18, "libero_mb": 2}, got
    assert got[2]["error_key"] == "error.quotaWrite" and got[3:] == [None, None, None], got


def test_the_copy_reads_the_next_block_while_the_previous_one_is_written_and_hashed_in_file_order():
    got = run(FAKE_OPFS + """
  await out(async () => {
    const step = 8 << 20, size = 3 * step + 5, ev = [], seen = [];
    const chunk = async (o, n) => { ev.push("read" + o / step); await new Promise(r => setTimeout(r, 10)); ev.push("got" + o / step); return new Uint8Array(n).fill(o / step + 1); };
    const f = await A.putChunks("files", "big", size, chunk, async (b, o) => { ev.push("after" + o / step); await new Promise(r => setTimeout(r, 30)); seen.push(o); });
    return [f.size, ev.indexOf("read1") < ev.indexOf("after0"), seen, files.get("big")[step], files.get("big")[size - 1]];
  });""")
    assert got == [3 * (8 << 20) + 5, True, [0, 8 << 20, 16 << 20, 24 << 20], 2, 4]


def test_a_failed_read_of_the_prefetched_block_still_removes_the_partial_file():
    got = run(FAKE_OPFS + """
  await out(async () => {
    const step = 8 << 20;
    let err = null;
    try { await A.putChunks("files", "big", 2 * step, async (o, n) => { if (o > 0) throw new Error("read failed"); return new Uint8Array(n); }); } catch (e) { err = e.message; }
    return [err, files.has("big")];
  });""")
    assert got == ["read failed", False]


def test_every_entry_of_idx_names_the_file_it_belongs_to():
    # lrFree (rust-worker.js) keeps what a file of files/ owns: the key of its centroid copy and the parts of an index still being written are not orphans
    names = ["a.mzML.mzidx", "a.mzML.cen.mzidx", "a.mzML.cen.key", "a.mzML.mzidx.part", "a.mzML.mzidx.sp.part", "a.mzML.cen.mzidx.part", "a.mzML.cen-tmp.mzML.mzidx"]
    got = run(f"await out(() => {json.dumps(names)}.map(A.idxOwner));")
    assert got == ["a.mzML"] * 6 + ["a.mzML.cen-tmp.mzML"]


def test_a_copy_refused_halfway_says_where_it_stopped_and_the_whole_size():
    """A 1.6 GB .raw that the browser refused at about 800 MB read «refused to write about 808 MB»: the offset of the stop, not the size of the file."""
    got = run(FAKE_OPFS + """
  await out(async () => {
    quotaLeft = 10 << 20;
    const size = 20 << 20;
    try { await A.putChunks("files", "big.raw", size, (o, n) => new Uint8Array(n)); return "written"; }
    catch (e) { return [JSON.parse(e), files.has("big.raw")]; }
  });""")
    assert got == [{"error_key": "error.quotaWrite", "params": {"serve_mb": 20, "scritti_mb": 10, "libero_mb": 100}}, False]


def test_a_partial_copy_refuses_ranges_that_are_not_ascending_whole_and_inside_the_file():
    got = run("""
  await out(async () => {
    const ok = A.rangesOk;
    let key = null;
    nav({ locks: { request: (k, o, fn) => Promise.resolve(fn()) }, storage: { getDirectory: async () => { throw new Error("the disk is not reached"); } } });
    try { await A.putSparse("files", "x", 10, [[6, 10], [0, 4]], async () => new Uint8Array(0)); } catch (e) { key = JSON.parse(e.message || String(e)).error_key; }
    return { good: [ok([[0, 4], [6, 10]], 10), ok([], 10), ok([[0, 0]], 10)],
             bad: [ok([[6, 10], [0, 4]], 10), ok([[0, 11]], 10), ok([[0, 4], [3, 6]], 10), ok([[1.5, 3]], 10), ok([[5, 3]], 10), ok([[0]], 10)], key };
  });""")
    assert got["good"] == [True, True, True]
    assert got["bad"] == [False] * 6
    assert got["key"] == "error.copyRanges"


# every way to replace a file (put, putChunks, putSparse, putStream, promote), with move(), with no move() and with a move() that fails, on a disk that takes only `quotaLeft` bytes
OVERWRITE = FAKE_OPFS + """
  const old = new Uint8Array(4).fill(1), neu = new Uint8Array(9).fill(2), piece = async (o, n) => neu.subarray(o, o + n);
  const OPS = { put: () => A.put("files", "t", neu), putChunks: () => A.putChunks("files", "t", 9, piece), putSparse: () => A.putSparse("files", "t", 9, [[0, 9]], piece),
    putStream: () => { let k = 0; return A.putStream("files", "t", async () => k++ ? null : neu); }, promote: () => A.promote("files", "s.part", "t") };
  const MOVES = { move: async function (d, n) { files.set(n, files.get(this.name)); files.delete(this.name); }, none: undefined, fails: async () => { throw new Error("move failed"); } };
  const sweep = async quota => { const out = {};
    for (const [m, fn] of Object.entries(MOVES)) for (const [k, op] of Object.entries(OPS)) {
      files.clear(); files.set("t", old); if (k === "promote") files.set("s.part", neu);
      FileSystemFileHandle.prototype.move = fn; quotaLeft = quota;
      const err = await op().then(() => null, e => JSON.parse(e).error_key);
      out[k + " " + m] = [err, [...files.get("t") || []].join(""), [...files.keys()].filter(n => n !== "t" && n !== "s.part")];
    }
    return out; };
"""


def test_a_file_is_replaced_whole_whatever_the_browser_has():
    got = run(OVERWRITE + "await out(() => sweep(Infinity));")
    assert len(got) == 15 and all(v == [None, "2" * 9, []] for v in got.values()), got


def test_a_write_that_fails_leaves_the_file_of_before():
    """#6947: the old file was removed or cut before the new one was whole, so a full disk left neither."""
    # 0 bytes: nothing fits; 5: the new file stops halfway (or, for a copy in place of move(), the old one is kept aside and the new one does not fit)
    # `over`: Chromium at its quota gives back a count near 2^32 for a short write, which is not a success
    for quota, over in ((0, "false"), (5, "false"), (0, "true"), (5, "true")):
        got = run(OVERWRITE + f"overCount = {over}; await out(() => sweep({quota}));")
        moved = got.pop("promote move")                                       # move() writes nothing: a full disk does not stop it
        assert moved == [None, "2" * 9, []]
        assert len(got) == 14 and all(v == ["error.quotaWrite", "1111", []] for v in got.values()), (quota, over, got)


def test_a_file_read_by_another_tab_is_replaced_when_the_reader_lets_it_go():
    """The other tab reads its index through a handle, which it closes when idle: the replacement waits for it, with move() and without; a reader that never ends is an error with a key."""
    got = run(OVERWRITE + """
  let busy = 0; const timer = globalThis.setTimeout; globalThis.setTimeout = (f, ms, ...a) => timer(f, ms > 100 ? 1 : ms, ...a);
  const taken = n => { if (n === "t" && busy > 0) { busy--; throw Object.assign(new Error("in use"), { name: "NoModificationAllowedError" }); } };
  const open = FileSystemFileHandle.prototype.createSyncAccessHandle; FileSystemFileHandle.prototype.createSyncAccessHandle = async function () { taken(this.name); return open.call(this); };
  const move = async function (d, n) { taken(n); return MOVES.move.call(this, d, n); };
  await out(async () => { const res = {};
    for (const [m, fn] of [["move", move], ["none", undefined]]) for (const times of [0, 3, Infinity]) {
      files.clear(); files.set("t", old); files.set("s.part", neu); FileSystemFileHandle.prototype.move = fn; busy = times;
      const err = await OPS.promote().then(() => null, e => JSON.parse(e)); res[m + " " + times] = [err && [err.error_key, err.params.file], files.get("t").join("")];
    }
    return res; });""")
    ok, held = [None, "2" * 9], [["error.fileInUse", "t"], "1111"]
    assert got == {f"{m} {n}": held if n == "Infinity" else ok for m in ("move", "none") for n in ("0", "3", "Infinity")}, got


def test_promote_waits_for_the_writer_of_the_same_file():
    got = run(FAKE_OPFS + """
  const keys = []; navigator.locks = { request: (key, o, fn) => { keys.push(key); return Promise.resolve(fn()); } };
  await out(async () => { files.set("s.part", new Uint8Array(3)); await A.promote("files", "s.part", "t"); return keys; });""")
    assert got == ["mzlab-file:files/t"]


def test_a_folder_is_looked_up_once_and_a_filtered_list_asks_only_the_files_it_wants():
    got = run("""
  let looked = 0, asked = [], fail = true;
  const h = name => ({ kind: "file", getFile: async () => { asked.push(name); return { size: 3, lastModified: 1 }; } });
  const files = { entries: async function* () { for (const n of ["a.mzML", "m.dam", "b.mzML"]) yield [n, h(n)]; } };
  const top = { getDirectoryHandle: async () => { looked++; if (fail) { fail = false; throw new Error("busy"); } return files; } };
  nav({ storage: { getDirectory: async () => ({ getDirectoryHandle: async () => top }) } });
  await out(async () => {
    let first = null; try { await A.list("files"); } catch (e) { first = e.message; }      // a failed lookup is not kept
    const some = (await A.list("files", n => n.endsWith(".dam"))).map(e => e.name), one = asked.splice(0);
    const all = (await A.list("files")).map(e => e.name);
    return [first, some, one, all, looked];
  });""")
    assert got == ["busy", ["m.dam"], ["m.dam"], ["a.mzML", "m.dam", "b.mzML"], 2]


def test_the_writer_for_old_safari_keeps_the_old_file_when_the_write_fails():
    """compat-scrivi-worker.js stands for createWritable, which leaves the file of before until the stream closes."""
    body = OVERWRITE + f"""
  globalThis.self = globalThis; const got = [], replies = []; globalThis.postMessage = m => replies.push(m.ok || m.name);
  await import({(WEB / "compat-scrivi-worker.js").as_uri()!r});
  await out(async () => {{
    for (const [m, fn] of Object.entries(MOVES)) for (const [quota, over] of [[Infinity, false], [0, false], [5, false], [5, true]]) for (const there of [true, false]) {{
      files.clear(); if (there) files.set("t", old);
      FileSystemFileHandle.prototype.move = fn; quotaLeft = quota; overCount = over; replies.length = 0;
      await self.onmessage({{ data: {{ id: 1, path: ["d", "t"], blob: new Blob([neu]) }} }});
      got.push([quota === Infinity, there, replies[0], [...files].map(([n, u]) => n + ":" + [...u].join(""))]);
    }}
    return got; }});"""
    got = run(body)
    assert len(got) == 24
    for fits, there, reply, files in got:
        assert [reply, files] == ([True, ["t:" + "2" * 9]] if fits else ["QuotaExceededError", ["t:1111"] if there else []]), got
