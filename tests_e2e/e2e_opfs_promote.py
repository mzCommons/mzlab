"""OPFS promote(): a file written under a temporary name takes its final name (the step that ends every index build). WebKit rejected move(name) with
"Not enough arguments": the file must arrive whole under the new name, the temporary one gone, on every engine (decoy: the bytes are those written). The worker of mzFinder (feat-worker.js), which keeps every table and detection, does the same with its own writer."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
WORKER = """
const A = await import(%r);
const out = [];
const data = new Uint8Array(70000).map((_, i) => (i * 31 + 7) & 255);
await A.put("idx", "t.mzidx.part", data);
const f = await A.promote("idx", "t.mzidx.part", "t.mzidx");
const back = new Uint8Array(await (await A.get("idx", "t.mzidx")).arrayBuffer());
const names = (await A.list("idx")).map(e => e.name);
await A.remove("idx", "t.mzidx");
postMessage({ size: f.size, same: back.length === data.length && back.every((v, i) => v === data[i]), names });
"""
r = Run(port=8975, wd="/tmp/wd_promote")
res = None
try:
    with sync_playwright() as p:
        pg = r.page(p)
        res = pg.evaluate("""async src => {
          const url = location.origin + '/static/archivio.js';
          const blob = new Blob([`self.onmessage = async () => { try { ${src.replace('%r', JSON.stringify('__URL__'))} } catch (e) { postMessage({ error: String(e && e.message || e) }); } };`.replace('__URL__', url)], { type: 'text/javascript' });
          const w = new Worker(URL.createObjectURL(blob), { type: 'module' });
          return await new Promise((ok, no) => { w.onmessage = e => ok(e.data); w.onerror = e => no(new Error(e.message)); setTimeout(() => no(new Error('timeout')), 20000); w.postMessage(0); });
        }""", WORKER)
        print("promote:", res)
        assert "error" not in res, res
        assert res["size"] == 70000 and res["same"], res
        assert "t.mzidx" in res["names"] and "t.mzidx.part" not in res["names"], res
        print("OK promote")
        # twice under one name: the second write replaces the first
        res = pg.evaluate("""async () => {
          const url = new URL('/static/mzfinder/feat-worker.js', location.href).href, m = await import(url), p = m.createFeatPool({ workerUrl: url, size: 1, wasm: {} });
          const b = n => new Uint8Array(n).map((_, i) => (i * 31 + n) & 255);
          await p.fs.write('mzlab/feat/promote/t.bin', b(90000)); await p.fs.write('mzlab/feat/promote/t.bin', b(70000));
          const back = await p.fs.read('mzlab/feat/promote/t.bin'), part = await p.fs.size('mzlab/feat/promote/t.bin.part');
          await p.fs.remove('mzlab/feat/promote/t.bin');
          return { size: back.length, same: b(70000).every((v, i) => v === back[i]), part };
        }""")
        print("mzFinder:", res)
        assert res["size"] == 70000 and res["same"] and res["part"] == -1, res
        print("OK mzFinder")
        # a file another worker holds for a moment is waited for, not an error (WebKit names it InvalidStateError, the others NoModificationAllowedError)
        res = pg.evaluate("""async () => {
          const url = new URL('/static/mzfinder/feat-worker.js', location.href).href, m = await import(url), p = m.createFeatPool({ workerUrl: url, size: 1, wasm: {} });
          await p.fs.write('mzlab/feat/promote/busy.bin', new Uint8Array(5000).fill(7));
          const src = `onmessage = async () => { let d = await navigator.storage.getDirectory(); for (const x of ['mzlab', 'feat', 'promote']) d = await d.getDirectoryHandle(x);
            const h = await (await d.getFileHandle('busy.bin')).createSyncAccessHandle(); postMessage('held'); setTimeout(() => { h.close(); postMessage('free'); }, 400); }`;
          const w = new Worker(URL.createObjectURL(new Blob([src], { type: 'text/javascript' }))), said = [];
          await new Promise((ok, no) => { w.onmessage = e => { said.push(e.data); ok(); }; w.onerror = e => no(new Error(e.message)); w.postMessage(0); });
          const back = await p.fs.read('mzlab/feat/promote/busy.bin').then(b => b.length, e => String(e && (e.text || e.message) || e));
          await p.fs.remove('mzlab/feat/promote/busy.bin'); w.terminate();
          return { back, said };
        }""")
        print("busy file:", res)
        assert res["back"] == 5000 and res["said"] == ["held", "free"], res
        print("OK busy file")
finally:
    r.close()
