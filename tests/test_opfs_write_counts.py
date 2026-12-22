"""Inject short OPFS writes into the workers. No truncated file may be reported complete."""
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
    load:async()=>({unzip:(_,read,sink)=>{sink.begin("p");sink.write(data);sink.end(true);return '{"files":[{"path":"p"}]}';}})};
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
