"""Inject OPFS faults into the map worker without requiring the WASM engine."""
from pathlib import Path
import subprocess


def test_tile_cache_write_counts():
    worker = (Path(__file__).parents[1] / "mzlab/web/rust-worker.js").read_text(encoding="utf-8")
    save = worker[worker.index("async function tilesSave("):worker.index("async function mapOp(")]
    script = """
import assert from "node:assert/strict";
const engine = {tiles_export: () => Uint8Array.of(1,2,3,4)};
const tilesFile = () => "tile.mzt";
const ARCH = {quotaError: async () => JSON.stringify({error_key:"error.quota",params:{}})};
let dir, events;
const tilesDir = async () => dir, postMessage = m => events.push(m.key);
for (const [counts, size, good] of [
  [[4],4,true], [[1,3],4,true], [[1,0],1,false], [[0],0,false],
  [[4294967288],1,false], [[1,4],4,false], [[1.5],4,false], [[4],3,false],
  [[4],5,false], [["quota"],0,false]
]) {
  events = [];
  let offset = 0;
  const handle = {
    truncate(n) {assert.equal(n,0);},
    write(bytes,{at}) {
      assert.equal(at,offset);
      assert.deepEqual([...bytes],[1,2,3,4].slice(at));
      const n = counts.shift();
      if (n === "quota") throw {name:"QuotaExceededError"};
      offset += n;
      return n;
    },
    flush(){}, getSize(){return size;}, close(){events.push("close");}
  };
  dir = {getFileHandle: async () => ({createSyncAccessHandle: async () => handle}),
         removeEntry: async name => events.push(name)};
  await tilesSave({name:"tile",slot:0,level:1});
  assert.deepEqual(events,good ? ["close"] : ["close","tile.mzt","error.quota"]);
}
"""
    subprocess.run(["node", "--input-type=module", "-e", save + script], check=True)
