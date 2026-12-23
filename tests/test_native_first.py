"""Native first view shares the worker's existing indexing pass."""
import shutil
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"


@pytest.mark.skipif(shutil.which("node") is None, reason="node is not installed")
def test_native_first():
    source = (WEB / "rust-nativo.js").read_text(encoding="utf-8")
    start = source.index("export async function buildNative(")
    build = source[start:source.index("\n}", start) + 2]
    script = """
import assert from 'node:assert/strict';
const reader = () => null, prints = () => null, lostOf = () => {};
const openSource = async () => ({close() {}});
const W = {copy: .1, sha: .2, open: .1, scans: .5, chrom: .1};
const PHASES = {1:'sha',4:'open',2:'scans',3:'chrom'}, SHOWN = {open:'open',scans:'scans',chrom:'chrom'};
const TICK=Infinity;
""" + build + """
for (const mode of ['index', 'old', 'already', 'survey']) {
  const events = [];
  globalThis.postMessage = (p,options) => events.push(structuredClone(p,options));
  const rt = Float64Array.of(1,2), tic = Float64Array.of(5,7);
  const st = { members:[{name:'a'}], c:3, rt: mode === 'already' ? rt : undefined };
  let builds = 0;
  function build(...args) {
    builds++;
    assert.equal(args[3], 3);
    const enter = args[8];
    enter(4);
    if (mode !== 'old') enter(0,rt,tic);
    assert.equal(events.length,1);
    enter(2);
    if (mode === 'survey') {
      const packet = Uint8Array.of(17,19);
      args[13](2,3,2,packet);
      assert.equal(packet.byteLength,0);
      args[13](3,3,2,Uint8Array.of(42));
    } else enter(2);
    enter(3);
    return 'ok';
  }
  assert.equal(await buildNative(build,{prepara:async()=>{}},{st,files:[{size:1}]},'name',null,p=>events.push(p),32),'ok');
  assert.equal(builds,1);
  assert.deepEqual(events.map(e=>e.phase),['open','scans','scans','chrom']);
  assert.equal(events.filter(e=>e.early_tic).length,mode==='survey'?2:mode==='index'?1:0);
  if(mode==='survey') {
    const preview = events[2];
    assert.deepEqual(preview.early_tic.rt,rt);
    assert.deepEqual(new Uint8Array(preview.early_tic.apex.buf),Uint8Array.of(17,19));
    assert.equal(preview.early_tic.apex.rt,2);
    assert.equal(preview.done,2);
    assert.ok(preview.frac<1 && preview.frac>=events[1].frac);
  }
  if(mode==='index') {
    assert.deepEqual(events[1].early_tic,{rt,tic,y:tic});
    assert.equal(events[1].frac,events[2].frac);
  }
}
"""
    subprocess.run(["node", "--input-type=module", "-e", script], check=True)
