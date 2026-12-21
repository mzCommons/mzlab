"""Offline acquisition context with synthetic DDA, XIC and survey responses."""
# covers: mzlab/web/libreria-contesto.js
import os
from pathlib import Path

from playwright.sync_api import sync_playwright

WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"
MODULES = {"libreria-contesto.js", "ident-controlli.js"}


def serve(route):
    name = route.request.url.removeprefix("http://127.0.0.1/")
    if name in MODULES:
        route.fulfill(path=WEB / name, content_type="text/javascript")
    elif not name:
        route.fulfill(body="<!doctype html><title>Acquisition context</title>", content_type="text/html")
    else:
        route.abort()


TEST = """async () => {
  const {acquisitionContext, retentionDelta} = await import('/libreria-contesto.js')
  const view = acquisitionContext(), file = {k:0}, sid = 9, q = {f:file,sid,prec:999,rt:999}
  const expect = (ok, reason) => {if (!ok) throw Error(reason)}
  const data = {idx:new Map([[sid,0],[10,1]]),lev:[2,3],prec:[400],tgt:[400.1],lo:[399.8],hi:[400.4],rt:[3.1],parent:[0]}
  const calls = []
  let share = 0.79, count = 2, nearest = 7
  window.E = {files:[file]}
  window.HR = {q:()=>'',prof:()=>({tol:5}),tolDa:()=>0.002,isHr:()=>true}
  window.DDA = {get:async k=>{calls.push('dda');return data}}
  window.J = async url=>{
    calls.push(url)
    if(url.startsWith('api/nearest_scan')) return {sid:nearest}
    const id = Number(new URL(url, location.href).searchParams.get('sid'))
    return {sid:id,level:id===8?2:1,rt:id===0?3.05:3.12,mz:[399.9,400,400.3],y:[20,90,10]}
  }
  window.fetch = async url=>{
    expect(url.startsWith('api/rawchecks?k=0&precursor=400&rt=3.000,3.200'), 'unexpected checks request')
    calls.push(url)
    return Response.json({rows:[{purity:share,n_purity:count,n_chimeric:1,window_assumed:true}]})
  }
  const trace = {rt:[1,2,3,3.1,3.2,4,5,6],y:[0,100,0,20,60,0,30,0]}
  window.getXic = async (...args)=>{
    expect(args.join(',')==='0,400,0.002,1','XIC must use the acquired ion and the survey level')
    calls.push('xic');return trace
  }
  const load = async query=>{let result;await view.load(query,v=>{result=v});return result}
  const start = performance.now()
  const a = await load(q)
  const elapsed = performance.now()-start
  expect(a.rt===3.1 && a.xic.rt===trace.rt && a.xic.y===trace.y, 'marker moved or trace copied')
  expect(a.ms1.source==='parent' && a.ms1.sid===0 && a.ms1.mz.length===3,'linked survey and neighbors')
  expect(a.precursor===400 && a.center===400.1 && a.bounds.lo===399.8 && a.bounds.hi===400.4,'asymmetric bounds')
  expect(a.aggregate.low && a.aggregate.scans===2 && a.aggregate.assumed,'aggregate independent of survey')
  expect(await load({...q,prec:501})===a && calls.length===4,'row change reread the event')
  expect(!calls.some(s=>s.includes('nearest_scan')), 'unexpected survey fallback')
  for(const other of [{avg:[9,10]},{camp:true},{dia:true},{sid:10},{sid:null},{sid:27}]){
    expect(await load({...q,...other})===null, 'unresolved or unsupported event')
  }
  file.acq=['DIA']
  expect(await load(q)===null,'file marked DIA')
  file.acq=[]
  data.parent[0]=8;data.lo[0]=null
  const b = await load(q)
  expect(b.bounds===null && b.ms1.source==='nearest' && Math.abs(b.ms1.offsetMin-0.02)<1e-8,'fallback provenance')
  nearest=null;data.parent[0]=null
  for (const fraction of [0.8,0.91,null]){
    share=fraction;count=share===null?0:1
    const f=E.files[0]={k:0}
    const c=await load({f,sid})
    expect(c.ms1===null && c.xic.y===trace.y,'missing survey should not lose trace')
    expect(share===null ? c.aggregate===null : c.aggregate.share===share && !c.aggregate.low,'share threshold or file slot reuse')
  }
  expect(retentionDelta({lib:'A',hint:'comparable',drt:-0.1})===-0.1,'signed RT')
  expect(retentionDelta({lib:'A',hint:'different',drt:-0.1})===null && retentionDelta({hint:'comparable'})===null,'unavailable RT')
  data.prec[0]=null
  view.clear()
  const missingIon=await load({f:E.files[0],sid})
  expect(missingIon.xic===null && missingIon.aggregate===null && missingIon.precursor===null,'invented precursor')
  data.prec[0]=400
  let resolve
  DDA.get=()=>new Promise(done=>{resolve=done})
  const pending=load({f:E.files[0],sid:11})
  view.clear();resolve(data)
  expect(await pending===undefined,'late result after close')
  const stale=load({f:E.files[0],sid})
  E.files[0]={k:0};resolve(data)
  expect(await stale===undefined,'late result after file replacement')
  return elapsed
}"""


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
    page = browser.new_page(offline=True)
    page.route("**/*", serve)
    page.goto("http://127.0.0.1/")
    elapsed_ms = page.evaluate(TEST)
    print(f"Acquisition context OK (synthetic first load {elapsed_ms:.2f} ms)")
    browser.close()
