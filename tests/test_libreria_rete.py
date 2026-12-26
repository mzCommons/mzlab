"""The network half of a library download (mzlab/web/libreria-rete.js) against a real local HTTP server, run by node: the bytes counted inside a piece, a dropped or silent
line continued from the byte it reached, a busy server asked again, a wrong piece asked from its start, several pieces at once only on a fast line, «Cancel» during a wait."""
import json
import subprocess
from pathlib import Path

NET = Path(__file__).resolve().parent.parent / "mzlab" / "web" / "libreria-rete.js"

# `plan(file, n, at)` says what the n-th request of a piece gets: a number of bytes after which the line drops, {silent: bytes}, {status}, {corrupt}, or nothing (all of it).
SETUP = """
const N=require(%r), http=require("http"), crypto=require("crypto"), hex=b=>crypto.createHash("sha256").update(b).digest("hex");
N.SET.waits.fill(5); N.SET.idle=30000;
const bodies=[0,1,2,3,4,5].map(i=>Buffer.alloc(400000).fill(i+1)), list=bodies.map((b,i)=>({file:i+".bin",size:b.length,sha256:hex(b)})), hits=[]; let plan=()=>null, ranges=true, slow=0, open=0, most=0, gate=()=>true;
const srv=http.createServer((q,r)=>{ const f=q.url.slice(1), i=parseInt(f), m=/bytes=(\\d+)-/.exec(q.headers.range||""), at=ranges&&m?Number(m[1]):0; hits.push([f,m?Number(m[1]):0]);
  const p=plan(i,hits.filter(h=>h[0]===f).length); let b=bodies[i].subarray(at); open++; most=Math.max(most,open); r.on("close",()=>open--);
  if(p&&p.status){ r.writeHead(p.status); return r.end(); } if(p&&p.corrupt){ b=Buffer.from(b); b[7]^=255; }
  r.writeHead(at?206:200,{"Content-Length":b.length,...(at?{"Content-Range":`bytes ${at}-${bodies[i].length-1}/${bodies[i].length}`}:{})});
  if(typeof p==="number"){ r.write(b.subarray(0,p),()=>setTimeout(()=>r.destroy(),30)); } else if(p&&p.silent!=null) r.write(b.subarray(0,p.silent)); else { const t=Date.now(), go=()=>{ if(gate()||Date.now()-t>20000) r.end(b); else setTimeout(go,2); }; setTimeout(go,slow); } });
await new Promise(ok=>srv.listen(0,"127.0.0.1",ok)); const base=`http://127.0.0.1:${srv.address().port}/`;
const all=async(o={})=>{ const kept={}, seen=[]; let e=null; try{ await N.fetchAll({fetchFn:(u,x)=>fetch(u,x),base,list:list.slice(0,o.n||1),signal:o.signal,kept:async i=>!!kept[i],save:async(i,b)=>{kept[i]=hex(b)===list[i].sha256;},onBytes:(b,d,w)=>{ seen.push([b,d,w]); if(o.see)o.see(b,d,w); }}); }catch(x){e=x.key;} return {e,kept,seen}; };
"""


def run(code):
    full = f"(async()=>{{{SETUP % str(NET)}{code}}})().then(r=>{{console.log(JSON.stringify(r));process.exit(0)}},e=>{{console.error(e);process.exit(1)}})"
    return json.loads(subprocess.run(["node", "-e", full], check=True, capture_output=True, encoding="utf-8", timeout=60).stdout)


def test_the_bytes_are_counted_inside_a_piece():
    r = run("const a=await all(); return a;")
    assert r["e"] is None and r["kept"] == {"0": True}
    assert r["seen"][0] == [0, 0, False] and r["seen"][-1] == [400000, 1, False]
    assert any(0 < b < 400000 for b, _, _ in r["seen"]), r["seen"]


def test_a_dropped_line_continues_from_the_byte_it_reached():
    r = run("plan=(i,n)=>n<8?50000:null; const a=await all(); return {...a,hits};")
    assert r["e"] is None and r["kept"] == {"0": True}, r       # more drops than waits: each one brought new bytes
    assert [h[1] for h in r["hits"]] == [50000 * k for k in range(8)]
    assert any(w for _, _, w in r["seen"]), "the page is told that the line is down"


def test_a_server_without_ranges_sends_the_piece_again_and_it_is_still_right():
    r = run("ranges=false; plan=(i,n)=>n===1?50000:null; const a=await all(); return {...a,hits};")
    assert r["e"] is None and r["kept"] == {"0": True} and len(r["hits"]) == 2


def test_a_silent_line_is_dropped_and_asked_again():
    # silent at byte 100000 whatever the request: on a busy machine the first answer can take longer than `idle`, and that request is asked again from the byte it had
    r = run("N.SET.idle=300; plan=()=>{const at=hits.at(-1)[1]; return at<100000?{silent:100000-at}:null}; const t=Date.now(), a=await all(); return {...a,hits,ms:Date.now()-t};")
    assert r["e"] is None and r["kept"] == {"0": True} and r["ms"] < 5000
    assert r["hits"][0] == ["0.bin", 0] and r["hits"][-1] == ["0.bin", 100000] and all(at < 100000 for _, at in r["hits"][:-1]), r


def test_a_line_that_brings_nothing_gives_up_and_keeps_the_other_pieces():
    r = run("plan=(i,n)=>i===1?0:null; const a=await all({n:3}); return {...a,hits};")
    assert r["e"] == "lib.dl.err.offline" and r["kept"]["0"] and "1" not in r["kept"]
    assert len([h for h in r["hits"] if h[0] == "1.bin"]) == 5


def test_a_busy_server_is_asked_again_and_a_missing_piece_is_not():
    r = run("plan=(i,n)=>n<3?{status:503}:null; const a=await all(), h1=hits.length; hits.length=0; plan=()=>({status:404}); const b=await all(); plan=()=>({status:429}); const c=await all(); return {a:a.e,h1,b:b.e,h2:hits.filter(h=>h).length,c:c.e};")
    assert r == {"a": None, "h1": 3, "b": "lib.dl.err.http", "h2": 6, "c": "lib.dl.err.http"}


def test_a_wrong_piece_is_asked_once_more_from_its_start():
    r = run("plan=(i,n)=>n===1?{corrupt:1}:null; const a=await all(), h=hits.slice(); hits.length=0; plan=()=>({corrupt:1}); const b=await all(); return {a:a.e,h,b:b.e,n:hits.length};")
    assert r == {"a": None, "h": [["0.bin", 0], ["0.bin", 0]], "b": "lib.dl.err.hash", "n": 2}


def test_pieces_come_together_only_on_a_fast_line():
    # after the first piece the server answers only once four requests are open together, so the count does not depend on the speed of the machine
    r = run("let four=false; gate=()=>hits.length<2||(four=four||open>=4); N.SET.fast=1; const a=await all({n:6}), m1=most; most=0; gate=()=>true; slow=40; N.SET.fast=1e12; const b=await all({n:6}); return {a:a.e,b:b.e,m1,m2:most,last:a.seen.at(-1),k:Object.values(a.kept)};")
    assert r["a"] is None and r["b"] is None and r["m1"] == 4 and r["m2"] == 1, r
    assert r["last"] == [2400000, 6, False] and r["k"] == [True] * 6


def test_cancel_stops_a_wait_at_once():
    r = run("N.SET.waits.fill(20000); plan=()=>0; const c=new AbortController(), t=Date.now(); const a=await all({n:2,signal:c.signal,see:(b,d,w)=>{ if(w) setTimeout(()=>c.abort(),20); }}); return {e:a.e,ms:Date.now()-t};")
    assert r["e"] == "lib.dl.err.cancelled" and r["ms"] < 3000
