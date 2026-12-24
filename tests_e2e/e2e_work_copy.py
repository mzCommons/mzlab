"""A copy of the user's saved work comes back whole: esporta-dati.js makes the copy, the site restores it over other work, and a cut copy,
a missing part or a full disk never costs anything in silence. Also the passage from the legacy database qqq_lab, interrupted half way."""
# covers: mzlab/web/esporta-dati.js, mzlab/web/esporta-dati-worker.js, mzlab/web/importa-dati.js, mzlab/web/zip-open.js, mzlab/web/qqq-db.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import json, tempfile, zipfile
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_work_copy.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + " | ".join(l.strip() for l in str(e).split("\n") if l.strip())[:600]))
r = Run(port=8893, wd="/tmp/wd_workcopy")
tmp = Path(tempfile.mkdtemp(prefix="workcopy"))
OPEN = """const open = (n, v, up) => new Promise((ok, no) => { const q = indexedDB.open(n, v); q.onupgradeneeded = () => up && up(q.result); q.onsuccess = () => ok(q.result); q.onerror = () => no(q.error); });
  const end = t => new Promise((ok, no) => { t.oncomplete = ok; t.onerror = t.onabort = () => no(t.error); });
  const all = (db, s) => new Promise(ok => { const out = {}, c = db.transaction(s).objectStore(s).openCursor(); c.onsuccess = () => { if (c.result) { out[c.result.key] = c.result.value; c.result.continue(); } else ok(out); }; });"""
# the work of a version 1.0: the stored notebook, a newer flush no engine confirmed, one list, one molecule, settings, a saved library and what must stay out of a copy
SEED = "async () => {" + OPEN + """
  const db = await open('mzlab_lab', 6, d => { d.createObjectStore('files'); d.createObjectStore('kv'); d.createObjectStore('user_lists', { keyPath: 'id' }); d.createObjectStore('manifest', { keyPath: 'path' }); d.createObjectStore('molecules', { keyPath: 'id' }); });
  const t = db.transaction(['kv', 'user_lists', 'molecules'], 'readwrite'), nb = (memo, at) => JSON.stringify({ _v: 2, _t: at, memo, session: [], ui: { files: [], panels: [] } });
  t.objectStore('kv').put(nb('stored', 1000), 'notebook'); t.objectStore('kv').put(3, 'schema'); t.objectStore('kv').put({ dir: 1 }, 'cartella.puntata');
  t.objectStore('user_lists').put({ id: 'usr_old', name: 'Old list', items: [] }); t.objectStore('molecules').put({ id: 'mol_old', name: 'Old molecule' });
  await end(t); db.close();
  const o = await open('qqq_lab', 3, d => { d.createObjectStore('files'); d.createObjectStore('kv'); d.createObjectStore('liste_utente', { keyPath: 'id' }); }), u = o.transaction(['files', 'kv', 'liste_utente'], 'readwrite');
  u.objectStore('files').put('bytes', 'a.mzML'); u.objectStore('kv').put(nb('legacy', 1), 'notebook'); u.objectStore('liste_utente').put({ id: 'usr_qqq', name: 'Legacy list', items: [] }); await end(u); o.close();
  localStorage.setItem('mzlab.nbpending', nb('last change', 2000)); localStorage.setItem('mzlab.calc', '{"from":"old"}'); localStorage.setItem('mzlab.llm.token', 'SECRET'); localStorage.setItem('mzlab.dev.copies', '3');
  const lib = await (await navigator.storage.getDirectory()).getDirectoryHandle('librerie', { create: true }), w = await (await lib.getFileHandle('mine.msp', { create: true })).createWritable(); await w.write('NAME: invented\\n'); await w.close();
}"""
STATE = "async () => {" + OPEN + """
  const db = await open('mzlab_lab'), kv = await all(db, 'kv'), out = { nb: JSON.parse(kv.notebook || '{}'), kv: Object.keys(kv).sort(), lists: Object.keys(await all(db, 'user_lists')).sort(), mols: Object.keys(await all(db, 'molecules')).sort(), calc: localStorage.getItem('mzlab.calc'), token: localStorage.getItem('mzlab.llm.token'), pending: localStorage.getItem('mzlab.nbpending') };
  db.close(); out.libs = {};
  try { for await (const [n, h] of (await (await navigator.storage.getDirectory()).getDirectoryHandle('librerie')).entries()) if (h.kind === 'file') out.libs[n] = await (await h.getFile()).text(); } catch (e) {}
  return out; }"""
def rezip(src, name, change):
    """The archive again, stored, with one entry changed (None = left out)."""
    out = tmp / name
    with zipfile.ZipFile(src) as a, zipfile.ZipFile(out, "w") as b:
        for i in a.infolist():
            d = change(i.filename, a.read(i))
            if d is not None: b.writestr(i.filename, d)
    return out
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        copy = tmp / "mzlab-dati-copy.zip"
        def leaves():
            # a page of the same address without the program, so that nothing but the seed is saved; the download helper of the page is given here
            q = b.new_context(accept_downloads=True).new_page(); q.goto(f"http://127.0.0.1:{r.port}/static/nomi.js"); q.evaluate(SEED)
            q.evaluate("() => { window.saveBlob = (b, name) => { const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = name; document.documentElement.append(a); a.click(); }; }")
            with q.expect_download(timeout=60000) as d: out = q.evaluate("async () => (await import('/static/esporta-dati.js')).run()")
            d.value.save_as(copy); assert out["unread"] == [] and out["name"].startswith("mzlab-dati-"), out
            z = zipfile.ZipFile(copy); assert z.testzip() is None
            assert set(z.namelist()) == {"manifesto.json", "localStorage.json", "indexeddb/kv.json", "indexeddb/user_lists.json", "indexeddb/molecules.json", "opfs/librerie/mine.msp"}, z.namelist()
            kv = json.loads(z.read("indexeddb/kv.json")); assert [x["key"] for x in kv] == ["notebook"], kv
            assert json.loads(kv[0]["value"])["memo"] == "last change", "the last change, not confirmed by the engine, is not in the copy"
            assert [x["key"] for x in json.loads(z.read("indexeddb/user_lists.json"))] == ["usr_old", "usr_qqq"], "a list of the legacy database is not in the copy"
            assert "SECRET" not in z.read("localStorage.json").decode()
        step("the copy holds everything the user made, the last change included", leaves)

        ctx = b.new_context(locale="en-US", accept_downloads=True, viewport={"width": 1280, "height": 900}, service_workers="block"); pg = ctx.new_page(); pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        base = f"http://127.0.0.1:{r.port}/"
        def fresh_page():
            pg.goto(base); pg.wait_for_function("typeof S !== 'undefined' && window.qqReady && window.MZLAB_RUST", timeout=60000); pg.evaluate("nbEnsure()")
        def present():
            """Other work on the new address, saved by the page itself."""
            pg.evaluate("""async () => { await LISTE.ready(); NB.memo = 'present work'; NB.onlyhere = 'x'; await nbSave(true); localStorage.setItem('mzlab.calc', '{"from":"new"}');""" + OPEN + """
              const db = await open('mzlab_lab'), t = db.transaction(['user_lists', 'molecules'], 'readwrite'); t.objectStore('user_lists').put({ id: 'usr_new', name: 'New list', items: [] }); t.objectStore('molecules').put({ id: 'mol_new' }); await end(t); db.close(); }""")
        def give(f):
            pg.set_input_files("#pick", str(f)); pg.wait_for_selector("#impdlg[open]", timeout=30000)
            pg.wait_for_function("!/wait/.test(document.querySelector('#uip-import-st').textContent)", timeout=60000)
        def cut():
            fresh_page(); present(); before = pg.evaluate(STATE)
            half = tmp / "mzlab-dati-cut.zip"; half.write_bytes(copy.read_bytes()[:-200])
            give(half); assert "damaged" in pg.inner_text("#uip-import-st") and not pg.locator("#uip-import-go").is_visible(), pg.inner_text("#impdlg")
            pg.click("#uip-import-no"); pg.wait_for_selector("#impdlg", state="detached"); assert pg.evaluate(STATE) == before
        step("a cut copy says it is damaged and changes nothing", cut)
        def partial():
            give(rezip(copy, "mzlab-dati-part.zip", lambda n, d: None if n == "indexeddb/user_lists.json" else b"[{]" if n == "indexeddb/molecules.json" else d))
            t = pg.text_content("#uip-import-missing"); assert "indexeddb/user_lists.json" in t and "indexeddb/molecules.json" in t, t
            pg.keyboard.press("Escape"); pg.wait_for_selector("#impdlg", state="detached")
        step("a copy without some of its parts names them before anything is restored", partial)
        def full():
            before = pg.evaluate(STATE)
            # the disk fills at the last record
            pg.evaluate("""() => { const put = IDBObjectStore.prototype.put; window.__put = put; IDBObjectStore.prototype.put = function (v, k) { if (this.name === 'molecules') { this.transaction.abort(); throw new DOMException('full', 'QuotaExceededError'); } return k === undefined ? put.call(this, v) : put.call(this, v, k); }; }""")
            give(copy)
            with pg.expect_download() as d: pg.click("#uip-import-go")
            assert "before-" in d.value.suggested_filename
            pg.wait_for_function("/unchanged/.test(document.querySelector('#uip-import-st').textContent)", timeout=30000)
            pg.evaluate("void (IDBObjectStore.prototype.put = __put)"); after = pg.evaluate(STATE)
            assert {**after, "nb": 0, "pending": 0} == {**before, "nb": 0, "pending": 0} and after["nb"]["memo"] == "present work", (before, after)
            pg.click("#uip-import-no"); pg.evaluate("NB.memo = 'still saves'; nbSave(true)"); assert pg.evaluate(STATE)["nb"]["memo"] == "still saves", "after a failed restore the page no longer saves"
        step("a full disk in the middle of the restore: the present work is whole and the page goes on saving", full)
        def comes_back():
            present(); give(copy); body = pg.inner_text("#impdlg"); assert "replace the present ones" in body and "downloaded first" in body, body
            if os.environ.get("SHOT"): pg.screenshot(path=os.environ["SHOT"])
            pg.evaluate("NB.memo = 'typed at the last moment'; nbSave()")
            with pg.expect_download() as d: pg.click("#uip-import-go")
            d.value.save_as(tmp / "before.zip")
            with pg.expect_navigation(timeout=30000): pass
            pg.wait_for_function("typeof S !== 'undefined' && window.qqReady", timeout=60000); pg.evaluate("nbEnsure()"); s = pg.evaluate(STATE)
            assert pg.evaluate("NB.memo") == "last change" and s["nb"]["memo"] == "last change" and "onlyhere" not in s["nb"], s["nb"]
            assert s["lists"] == ["usr_new", "usr_old", "usr_qqq"] and s["mols"] == ["mol_new", "mol_old"] and s["calc"] == '{"from":"old"}' and s["libs"] == {"mine.msp": "NAME: invented\n"} and "cartella.puntata" not in s["kv"], s
            z = zipfile.ZipFile(tmp / "before.zip"); assert json.loads(json.loads(z.read("indexeddb/kv.json"))[0]["value"])["memo"] == "typed at the last moment", "the copy of the replaced work lacks its last change"
        step("the copy restored over other work: the restored notebook survives the reload, the replaced work was downloaded first", comes_back)
        def undo():
            give(tmp / "before.zip")
            with pg.expect_navigation(timeout=30000): pg.click("#uip-import-go")
            pg.wait_for_function("typeof S !== 'undefined' && window.qqReady", timeout=60000); pg.evaluate("nbEnsure()")
            assert pg.evaluate("[NB.memo, NB.onlyhere]") == ["typed at the last moment", "x"]
        step("the downloaded copy brings the replaced work back", undo)
        def interrupted(move, fault):
            # Exercise the shipped worker against real storage. Interrupt only the operation under test.
            test = b.new_context(service_workers="block")
            page = test.new_page(); page.goto(base + "static/nomi.js"); page.evaluate(SEED)
            worker = "**/esporta-dati-worker.js*"
            setup = "" if move else "delete FileSystemFileHandle.prototype.move;"
            if fault == "short":
                setup += """const proto = FileSystemSyncAccessHandle.prototype, put = proto.write;
                  proto.write = function(data, opts) { return opts.at ? 4294967288 : put.call(this, data.subarray(0, 1), opts); };"""
            elif fault in ("close", "reject"):
                setup += """const stream = FileSystemWritableFileStream.prototype, put = stream.write;
                  stream.write = async function(data) { await put.call(this, data.subarray(0, 1));
                    if (MODE) throw new Error("full");
                    postMessage({paused:true}); await new Promise(() => {}); };""".replace("MODE", json.dumps(fault == "reject"))
            def inject(route):
                response = route.fetch()
                route.fulfill(response=response, body=setup + "\n" + response.text())
            test.route(worker, inject)
            try:
                reply = page.evaluate("""async () => {
                  const w = new Worker('/static/esporta-dati-worker.js', {type:'module'});
                  return new Promise((ok, fail) => {
                    w.onerror = e => fail(e.message); w.onmessage = e => ok(e.data);
                    w.postMessage({op:'opfs', files:[{path:'librerie/mine.msp', bytes:new TextEncoder().encode('replacement')}]});
                  });
                }""")
                if fault == "close": assert reply.get("paused"), reply
                else: assert reply.get("failed") == (["librerie/mine.msp"] if fault else []), reply
                page.close()
                reopened = test.new_page(); reopened.goto(base + "static/nomi.js")
                libs = reopened.evaluate(STATE)["libs"]
                assert libs["mine.msp"] == ("NAME: invented\n" if fault else "replacement"), libs
                if fault == "reject": assert "replacement" in [v for k, v in libs.items() if k.endswith(".tmp")], libs
            finally: test.close()
        for move, fault in [(True, "short"), (False, "short"), (False, "reject"), (False, "close"), (False, "")]:
            step(f"library after reopening, move={move}, {fault or 'complete'}", lambda: interrupted(move, fault))


        def no_room():
            """The copy holds a library of 8 MB and the browser has room for 1."""
            big = rezip(copy, "mzlab-dati-big.zip", lambda n, d: json.dumps({**json.loads(d), "files": [{**f, "bytes": 8 << 20} if f["name"].endswith("mine.msp") else f for f in json.loads(d)["files"]]}).encode() if n == "manifesto.json" else b"x" * (8 << 20) if n.endswith("mine.msp") else d)
            cdp = ctx.new_cdp_session(pg); origin = base[:-1]; used = cdp.send("Storage.getUsageAndQuota", {"origin": origin})["usage"]; give(big)
            cdp.send("Storage.overrideQuotaForOrigin", {"origin": origin, "quotaSize": used + (1 << 20)}); pg.click("#uip-import-go")
            pg.wait_for_function("/except 1 library/.test(document.querySelector('#uip-import-st').textContent)", timeout=30000); assert "mine.msp" in pg.inner_text("#uip-import-st")
            cdp.send("Storage.overrideQuotaForOrigin", {"origin": origin}); assert pg.evaluate(STATE)["libs"] == {"mine.msp": "NAME: invented\n"}, "the library already here was lost"
            with pg.expect_navigation(timeout=30000): pg.click("#uip-import-go")
        step("no room for a library: it is named, the older one of that name stays, the page waits for the user", no_room)

        LEGACY = "async cut => {" + OPEN + """
          for (const n of ['qqq_lab', 'mzlab_lab']) await new Promise(ok => { const q = indexedDB.deleteDatabase(n); q.onsuccess = q.onerror = q.onblocked = ok; });
          const o = await open('qqq_lab', 3, d => { d.createObjectStore('files'); d.createObjectStore('kv'); d.createObjectStore('liste_utente', { keyPath: 'id' }); }), t = o.transaction(['files', 'kv', 'liste_utente'], 'readwrite');
          for (const n of ['a', 'b', 'c']) t.objectStore('files').put('bytes ' + n, n + '.mzML'); t.objectStore('kv').put('{"memo":"old"}', 'notebook'); t.objectStore('liste_utente').put({ id: 'l1' }); await end(t); o.close();
          const M = await import('/static/qqq-db.js'), put = IDBObjectStore.prototype.put, see = async () => { const d = await open('mzlab_lab'), v = { files: Object.keys(await all(d, 'files')), kv: await all(d, 'kv'), lists: Object.keys(await all(d, 'user_lists')) }; d.close(); return v; };
          let n = 0; IDBObjectStore.prototype.put = function (v, k) { if (++n === cut) { this.transaction.abort(); throw new DOMException('stopped', 'QuotaExceededError'); } return k === undefined ? put.call(this, v) : put.call(this, v, k); };
          (await M.lab()()).close(); IDBObjectStore.prototype.put = put; const first = await see();
          (await M.lab()()).close(); const second = await see();
          for (let i = 0; i < 3; i++) (await M.lab()()).close();
          return { n, first, second, last: await see(), left: (await indexedDB.databases()).map(d => d.name) }; }"""
        def legacy():
            q = b.new_context().new_page(); q.goto(base + "static/nomi.js")
            for cut in range(1, 12):
                s = q.evaluate(LEGACY, cut); why = f"stopped at write {cut}: {s}"
                for k in ("second", "last"): assert s[k]["files"] == ["a.mzML", "b.mzML", "c.mzML"] and s[k]["kv"].get("notebook") == '{"memo":"old"}' and s[k]["lists"] == ["l1"], why
                assert s["last"]["kv"]["migration_status"] == "cleaned" and "qqq_lab" not in s["left"], why
                assert not s["first"]["kv"].get("migrated_from") or s["first"]["lists"] == ["l1"], why
        step("the passage from qqq_lab, stopped at any write, is finished at the next start", legacy)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
print("ERRORS", r.errs)
for s in steps: print("  ", s)
fails = [s for s in steps if s[1] != "ok"]
print(("FAIL " if fails or r.errs else "OK ") + "e2e_work_copy"); sys.exit(1 if fails or r.errs else 0)
