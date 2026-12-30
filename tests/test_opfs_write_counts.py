"""Inject short OPFS writes into the workers. No truncated file may be reported complete."""
import json
from pathlib import Path
import subprocess

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"

SCRIPT = r"""
const assert = require("node:assert/strict"), fs = require("node:fs"), vm = require("node:vm");
async function exercise(worker, mode) {
  let size = 0, closed = false, removed = false, reply;
  const h = {
    truncate() { size = 0; }, flush() {}, close() { closed = true; },
    write(data, {at}) {
      const n = ({zero:0, large:4294967288, short:at ? 0 : 1, fraction:1.5})[mode] ?? data.length;
      size = at + Math.min(data.length, n);
      return n;
    },
    getSize: () => mode === "size" ? size - 1 : size,
  };
  const dir = {getDirectoryHandle:async()=>dir, removeEntry:async()=>{removed=true;},
    getFileHandle:async name=>({name, createSyncAccessHandle:async()=>h, getFile:async()=>({size})})};
  const data = new Uint8Array([9,8,7]), blob = new Blob([data]);
  const ctx = {Uint8Array, TextEncoder, Blob, DOMException, FileReaderSync:class {},
    postMessage:msg=>{reply=msg;}, navigator:{storage:{getDirectory:async()=>dir}},
    replaceFile:async()=>{},
    load:async()=>({unzip:(_,name,read,sink)=>{sink.begin("p");sink.write(data);sink.end(true);return '{"files":[{"path":"p"}]}';}})};
  ctx.self=ctx;
  const source=fs.readFileSync(worker+".js","utf8").replace(/^import .*$/mg,"").replace(/^export /mg,"");
  vm.runInNewContext(source,ctx);
  const send = op=>ctx.onmessage({data:{id:"p",op,path:["p"],data,blob}});
  try {
    if(worker==="zip-worker") await ctx.run({blob,tag:"t"});
    if(worker==="compat-scrivi-worker") await send("write");
    if(worker==="export-worker") {
      await send("open"); await send("put"); if(reply.op==="ack") await send("end");
    }
    if(worker==="normative-importa-worker") await ctx.put("p",data);
  } catch(e) {reply={message:e.message};}
  const label=worker+" "+mode+" "+JSON.stringify(reply);
  assert.equal(JSON.stringify(reply||{}).includes("storage full"),mode!=="ok",label);
  assert(closed,label);
  assert.equal(removed,mode!=="ok",label);
  if(mode==="ok") assert.equal(size,data.length,label);
}
(async()=>{
  for(const name of ["zip-worker","export-worker","normative-importa-worker","compat-scrivi-worker"])
    for(const mode of ["ok","zero","large","short","fraction","size"]) await exercise(name,mode);
})().catch(e=>{console.error(e);process.exitCode=1;});
"""


def test_worker_write_counts():
    subprocess.run(["node", "-e", SCRIPT], check=True, cwd=WEB)


POOL = r"""
const assert = require("node:assert/strict");
const sources = JSON.parse(process.argv[1]);
let disk, mode, closed;
const said = (data, at) => ({zero:0, large:4294967288, short:at ? 0 : 1, fraction:1.5})[mode] ?? data.length;
const dir = {
  async *entries() { for (const n of [...disk.keys()]) yield [n, { kind: "file", getFile: async () => ({ lastModified: n === "old" ? 0 : Date.now() }) }]; },
  removeEntry: async n => { assert(disk.delete(n), "nothing to remove: " + n); },
  getFileHandle: async (n, o) => {
    if (o && o.create) disk.set(n, disk.get(n) || 0);
    assert(disk.has(n), "no file " + n);
    return { getFile: async () => ({ size: disk.get(n) }),
      ...(mode.endsWith("nomove") ? {} : { move: async (d, to) => { disk.set(to, disk.get(n)); disk.delete(n); } }),
      createSyncAccessHandle: async () => ({ truncate: k => disk.set(n, k), flush() {}, close() { closed++; },
        getSize: () => disk.get(n) - (mode === "size" ? 1 : 0),
        write(data, { at }) {
          if (mode === "quota" || (mode === "quota nomove" && n === "t.mzfeat")) throw Object.assign(new Error("full"), { name: "QuotaExceededError" });
          const k = said(data, at); disk.set(n, at + Math.min(data.length, k)); return k;
        } }) };
  },
};
const { writeFile, exportTo, describe } = new Function("dirOf", sources + "\nreturn { writeFile, exportTo, describe };")(async () => { if (mode === "quota folder") throw Object.assign(new Error("full"), { name: "QuotaExceededError" }); return dir; });
(async () => {
  // the sinks of the .wasm give back an error of their callback without its key
  const wasm = write => { try { write(0, Uint8Array.of(1, 2)); write(2, Uint8Array.of(3)); return "done"; } catch (e) { throw JSON.stringify({ error_key: "error.io", params: {} }); } };
  for (const m of ["ok", "ok nomove", "zero", "large", "short", "fraction", "size", "quota", "quota nomove", "quota folder"]) for (const what of ["file", "export"]) {
    if (what === "export" && m.endsWith("nomove")) continue;
    disk = new Map(); mode = m; closed = 0;
    let key = "", words = "", out;
    try { out = await (what === "file" ? writeFile("mzlab/feat/t.mzfeat", Uint8Array.of(9, 8, 7)) : exportTo("t.mzfeat", wasm)); } catch (e) { const d = describe(e); key = d.key; words = d.params.message; }
    const label = m + " " + what;
    assert.equal(key, m.startsWith("ok") ? "" : "flow.start.no.space", label);
    assert.equal(/no space left/.test(words), !m.startsWith("ok"), label);   // the words of the Pipeline panel
    assert.deepEqual([...disk].map(([n, size]) => [what === "export" ? n.replace(/^[\da-f-]{36}-/, "") : n, size]), m.startsWith("ok") ? [["t.mzfeat", 3]] : [], label);
    assert(closed || m === "quota folder", label);
    if (what === "export" && m === "ok") assert.deepEqual(out, { file: { size: 3 }, summary: "done" });
  }
  // two exports of one kind at once write a file each; one left there long ago goes away
  disk = new Map([["old", 5]]); mode = "ok";
  await Promise.all([exportTo("export-mztab.tmp", wasm), exportTo("export-mztab.tmp", wasm)].map(p => p.catch(e => assert.fail(e))));
  assert.deepEqual([disk.size, disk.has("old")], [2, false]);
})().catch(e => { console.error(e); process.exitCode = 1; });
"""


def test_pool_worker_write_counts():
    """feat-write.js under feat-worker.js: the tables and exports of the pipeline are whole or absent, and a full disk has its own message."""
    root = WEB.parents[1]
    js = (root / "TP_Mine/files/feat-worker.js").read_text(encoding="utf-8")

    def cut(start, end):
        return js[js.index(start):js.index(end, js.index(start))]

    sources = (root / "TP_Mine/files/feat-write.js").read_text(encoding="utf-8").replace("export ", "") + cut("async function writeFile(", "const hex = buf") + cut("async function exportTo(", "function memSink(") + cut("function describe(e)", "// the Banco 2b")
    subprocess.run(["node", "-e", POOL, json.dumps(sources)], check=True)
    for page in ("flow/lazy/flow-ui.js", "mzlab/web/lang/en/flow-button.js"):
        assert '"flow.start.no.space": "' in (root / page).read_text(encoding="utf-8"), page
