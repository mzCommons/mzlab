"""Opening plot heights, verified MS² children, stale replies and cursor handoff."""
from pathlib import Path
import shutil
import subprocess

import pytest


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_first_plot_heights():
    source = (Path(__file__).resolve().parents[1] / "mzlab/web/tabs.js").read_text()
    fn = source[source.index("function firstPlotHeights("):source.index("function ticSpecHeights(")]
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=fn + r"""
import assert from "node:assert/strict";
for (const n of [2,3]) {
  for (const gap of [0,6,12]) {
    for (const height of [350,570,613,720,815,1000,1300]) {
      const [c,s] = firstPlotHeights(height,gap,n===3);
      assert.ok(c>=190 && s>=190);
      const used = c+(n-1)*(s+gap);
      const expected = Math.min(330+(n-1)*(310+gap), Math.max(height,190*n+(n-1)*gap));
      assert.equal(used,expected);
    }
  }
}
""")


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_manual_child_navigation():
    web = Path(__file__).resolve().parents[1] / "mzlab/web"
    src = (web / "tic-provvisorio.js").read_text(encoding="utf-8")
    stub = 'const createXicProv = () => ({panel: () => null, adopt() {}, sync() {}, drop() {}});'
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', stub)
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=BROWSER + src + r"""
pre = {tab:"pre",y:0,h:120,w:640,cur:1,el:{classList:{toggle() {}},removeAttribute() {},
  removeEventListener() {},querySelectorAll: () => [],querySelector: () => null}};
E.panels.push(pre,{tab:"pre",y:126,h:120},{tab:"other",y:400,h:300});
shownKey = "sample"; lastCur = pre.cur;
const product = (parent, fields) => packet(parent+1, {level:2,parent,prec:250,parentSource:"master",...fields});
let reply = {}, release;
window.MZLAB_LR = {earlyScan: (_,q) => {
  if (q.rt != null) return packet(q.rt);
  if (q.k != null) return reply.delay ? new Promise(r => {release=r;}) : product(q.parent,{k:q.k,...reply});
  return product(q.parent, reply);
}};
await askScan(0);
assert.equal(child.h.parent,0);
await stepChild(-1); assert.equal(child.h.k,1);
for (reply of [{k:1},{sample:2},{parent:1},{polarity:-1},{lo:4,hi:2},{level:1}]) {
  await stepChild(1); assert.equal(child.h.k,1);
}
reply = {};
const keys = childBox.querySelector("canvas");
let stopped = false;
keys.keydown({currentTarget:keys,key:"ArrowRight", preventDefault(){}, stopPropagation(){stopped=true;}});
await Promise.resolve();
assert.ok(stopped); assert.equal(child.h.k,2); assert.equal(chosen,lastCur);
await stepChild(-1); assert.equal(child.h.k,1); assert.equal(child.h.manual,true);
reply = {delay:true};
const late = stepChild(1);
reply = {}; await askScan(0); release(product(0,{k:2})); await late;
assert.equal(child.h.k,1);

// Choose a non-default child, zoom the survey, then finish the index.
await stepChild(1);
const tic = pre.cv = el("canvas"), survey = sbox.querySelector("canvas");
const ms2 = childBox.querySelector("canvas"), {range} = exerciseZoom(survey);
const file = {file:"sample", k:0, lv:1, rt_min:0, rt_max:12, ms1:6, ms2:6};
pre.id = 1; pre.zoom = [0.5, 1.5];
const panel = adopt("full",file,640,120), pair = take(panel);
assert.equal(panel.cv,tic); assert.equal(pair.survey,survey); assert.equal(pair.product,ms2);
const sp = {id:2,link:1,duo:3}, productPanel = {id:3,dda:2};
E.panels = [panel,sp,productPanel]; E.files = [file]; S.sess = {};
const J = url => {
  const q = new URL(url,"https://local.invalid/").searchParams;
  if (q.get("scank") === "0") return {si:4,sid:89,rt:1};
  if (q.get("scank") === "2") return {si:6,sid:91,rt:2};
  return null;
};
let selection;
window.DDA = {get:async()=>({parent:[89],idx:new Map([[91,0]])}),
  selectMs2:(p,sid,opts)=>{selection={p,sid,opts};}};
assert.ok(spectrumAt(panel,sp,file));
await new Promise(r=>setImmediate(r));
assert.equal(panel.cur,1); assert.equal(sp.si,4);
assert.deepEqual(panel.zoom,[0.5,1.5]); assert.deepEqual(sp.zoom,range);
assert.equal(selection.p,productPanel); assert.equal(selection.sid,91);
assert.equal(selection.opts.auto,false); assert.equal(selection.opts.zoom,false);
""")


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_early_child_view():
    web = Path(__file__).resolve().parents[1] / "mzlab/web"
    src = (web / "tic-provvisorio.js").read_text(encoding="utf-8")
    stub = 'const createXicProv = () => ({panel: () => null, adopt() {}, sync() {}, drop() {}});'
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', stub)
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=BROWSER + src + r"""
pre = {tab:"pre",y:0,h:120,w:640,cur:1,el:{classList:{toggle() {}},removeAttribute() {},
  removeEventListener() {},querySelectorAll: () => [],querySelector: () => null}};
E.panels.push(pre,{tab:"pre",y:126,h:120},{tab:"other",y:400,h:300});
shownKey = "sample"; lastCur = pre.cur;
const product = (parent, fields) => packet(parent+1, {level:2,parent,prec:250,parentSource:"master",...fields});
let reply = {}, release;
window.MZLAB_LR = {earlyScan: (_,q) => {
  if (q.rt != null) return packet(q.rt);
  if (q.parent === 2) return new Promise(r => {release=r;});
  return product(q.parent, reply);
}};
await askScan(0);
assert.equal(child.h.parent,0);
assert.deepEqual(plots.slice(-2),[[1,"blue",2],[2,"red",2]]);
assert.equal(childBox.querySelector("h3").textContent,"MS² · m/z 250 · 2");
assert.equal(sbox.style.top,"252px"); assert.equal(childBox.style.top,"398px");
assert.equal(host.style.minHeight,"554px");
const first = sbox, second = childBox;
const pending = askScan(2);
await Promise.resolve();
assert.equal(child,null);
reply = {parentSource:"dependent"};
await askScan(4);
release(product(2)); await pending;
assert.equal(child.h.parent,4); assert.equal(pre.cur,1);
assert.equal(sbox,first); assert.equal(childBox,second);
for (reply of [{level:1},{parent:1},{polarity:-1},{parentSource:"nearest"},{prec:null},{n:3},{scans:9},{k:7}]) {
  await askScan(4);
  assert.equal(child,null); assert.ok(!second.isConnected); assert.ok(first.isConnected);
}
const changed = askScan(2); await Promise.resolve();
pre.cur = 3; release(product(2)); await changed;
assert.equal(child,null);
// A mouse click writes the cursor in mouseup, after the panel's pointerup.
lastCur = pre.cur;
frame = null;
follow();
pre.cur = 4;
frame();
await Promise.resolve();
assert.equal(chosen,4);
assert.equal(scan.h.k,4);
const closing = askScan(2); await Promise.resolve();
chosen = lastCur = 3; pre.cur = 4; follow();
const file = {file:"sample", k:0, lv:1, rt_min:0, rt_max:12, ms1:6, ms2:6};
const panel = adopt("full",file,640,120), sp = {};
frame(); release(product(2)); await closing;
assert.equal(child,null); assert.equal(sbox,null); assert.equal(host.style.minHeight,"");
assert.equal(take(panel),undefined);
assert.equal(spectrumAt(panel,sp,file),true);
assert.equal(panel.cur,4); assert.equal((sp.r0+sp.r1)/2,4);
assert.equal(spectrumAt(panel,sp,file),false);
tics.set("sample",{rt:[1,2,3],y:[NaN,4,4]}); shownKey = "sample"; assert.equal(apex(),2);
reply = {}; pre = panel; lastCur = pre.cur;
await askScan(4);
const survey = sbox.querySelector("canvas"), ms2 = childBox.querySelector("canvas");
assert.equal(typeof ms2.keydown,"function");
assert.equal(ms2["aria-keyshortcuts"],"ArrowLeft ArrowRight");
const {events, range} = exerciseZoom(survey);
chosen = null;
adopt("full",file,640,120);
assert.equal(take({}),undefined);
const pair = take(panel);
assert.equal(pair.survey,survey); assert.equal(pair.product,ms2);
assert.equal(ms2.keydown,undefined);
assert.equal(ms2["aria-keyshortcuts"],undefined);
assert.equal(ms2.title,undefined);
assert.deepEqual(events,{});
const next = {};
assert.ok(spectrumAt(panel,next,file));
assert.deepEqual(next.zoom,range);
assert.equal(surveyZoom,null);
assert.equal(take(panel),undefined);
assert.equal(usableTic({rt:[1,2],y:[0,0]}),false);
assert.equal(usableTic({rt:[1,2],y:[NaN,Infinity]}),false);
assert.equal(usableTic({rt:[1,2],tic:[1]}),false);
assert.equal(usableTic({rt:[1,2],tic:new Float64Array([0,5])}),true);
""")


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_late_survey():
    web = Path(__file__).resolve().parents[1] / "mzlab/web"
    src = (web / "tic-provvisorio.js").read_text(encoding="utf-8")
    stub = 'const createXicProv = () => ({panel: () => null, sync() {}, drop() {}});'
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', stub)
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=BROWSER + src + r"""
const panel = {y:0,h:120,w:640};
let release;
const UPBUSY = 1, CONVROWS = {rows:[{name:"sample"}]}, closePanel = () => {}, syncWork = () => {};
const late = {name:"sample", early_tic:{rt:[1,2,3], y:[0,9,4]}};
panel.tab = "pre"; E.panels = [panel]; pre = panel; shownKey = "sample";
panel.cur = lastCur = 2;
const calls = [];
let cached;
window.MZLAB_LR = {earlyTic: () => cached, earlyScan: (_,q) => {
  calls.push(q); return new Promise(r => {release=r;});
}};
onIndex(late); // trace only
cached = {apex:{rt:1}}; onIndex(late);
cached.apex.rt = 2;
chosen = 2; onIndex(late); chosen = null;
panel.cur = 1; onIndex(late); panel.cur = 2;
S.sess = true; onIndex(late); S.sess = false;
onIndex({...late,name:"other"});
assert.deepEqual(calls,[]);
onIndex(late); onIndex(late);
assert.deepEqual(calls,[{rt:2}]);
panel.cur = 3; release(packet(1)); await Promise.resolve();
assert.equal(scan,null);
panel.cur = 2; onIndex(late);
assert.equal(calls.length,1);
pre = {...panel}; E.panels = [pre];
onIndex(late); release(packet(1,{polarity:0})); await Promise.resolve();
assert.equal(scan.h.k,1); assert.equal(calls.length,2);
onIndex(late); assert.equal(calls.length,2);
CONVROWS.rows[0].state = "cancel"; onIndex(late);
assert.equal(pre,null); assert.equal(scan,null);
assert.equal(calls.length,2);
""")


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_cached_apex_selection_and_relative_zoom():
    src = (Path(__file__).resolve().parents[1] / "mzlab/web/tic-provvisorio.js").read_text()
    stub = 'const createXicProv = () => ({panel: () => null, adopt() {}, wire() {}});'
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', stub)
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=BROWSER + src + r"""
const hostWidth = () => 640, syncWork = ctl, fitWidth = ctl, noExt = x => x;
const hd = {insertBefore() {}, querySelector: () => null};
const addPanel = (_,p) => {
  p.el = {classList:{toggle() {}}, addEventListener, removeEventListener() {}, setAttribute() {},
    removeAttribute() {}, querySelectorAll: () => [], querySelector: q => q === ".hd" ? hd : null};
  E.panels = [p]; return p;
};
const file = {file:"sample", k:0, lv:1, rt_min:0, rt_max:5, ms1:5, ms2:0};
const cached = {rt:2, buf:packet(1,{polarity:0})};
window.MZLAB_LR = {earlyTic: () => ({apex:cached}), earlyScan: (_,q) => q.rt===2 ? cached.buf : null};
I18N.t = (key,v={}) => key==="load.sprov.pending" ? "pending "+v.rt : v.rt;
for (const zoom of [null,[10,60]]) {
  const values = [39,390,78];
  tics.set("sample",{rt:[1,2,3],y:values}); shownKey="sample";
  create(); await Promise.resolve();
  assert.equal(pre.norm100,true);
  assert.deepEqual(pre._pre().y,[39,390,78]);
  const first = sbox;
  for (const rt of [3,2,1]) {
    pre.cur=rt; follow(); frame(); await Promise.resolve();
    assert.equal(sbox,first); assert.ok(first.isConnected);
    assert.equal(scan.h.rt,2);
    assert.equal(first.querySelector("h3").textContent,rt===2?"MS¹ · 2":"MS¹ · 2 · pending "+rt);
  }
  pre.zoom=[0.5,2.5]; pre.zoomY=zoom;
  const panel=adopt("full",file,640,120), sp={};
  assert.equal(!!panel.norm100,!!zoom);
  assert.deepEqual(panel.zoomY,zoom); assert.deepEqual(panel.zoom,[0.5,2.5]);
  assert.equal(take(panel),undefined);
  assert.equal(spectrumAt(panel,sp,file),true);
  assert.equal((sp.r0+sp.r1)/2,1);
  assert.equal(pendingSelection,false);
}
""")


BROWSER = r"""
function exerciseZoom(survey) {
  const events = {};
  survey.addEventListener = (name, fn, options) => {
    events[name] = fn;
    options.signal.addEventListener("abort", () => delete events[name]);
  };
  survey.setPointerCapture = () => {};
  survey.getBoundingClientRect = () => ({left:0});
  bindSurvey(survey);
  const down = () => events.pointerdown({button:0, isPrimary:true, pointerId:3, clientX:450});
  down(); events.pointercancel(); events.pointerup({pointerId:3, clientX:120});
  assert.equal(surveyZoom,null);
  down(); events.pointerup({pointerId:3, clientX:120});
  assert.ok(surveyZoom[0] < surveyZoom[1]);
  events.dblclick();
  assert.equal(surveyZoom,null);
  events.keydown({key:"+",preventDefault(){},stopPropagation(){}});
  const range = surveyZoom;
  assert.ok(range && range[0] < range[1]);
  return {events, range};
}
function packet(k, fields = {}) {
  const h = {schema:"early_scan/1", n:2, k, rt:k+1, scans:12, level:1, polarity:1, ...fields};
  const text = new TextEncoder().encode(JSON.stringify(h)), b = new Uint8Array(4+text.length+32);
  new DataView(b.buffer).setUint32(0,text.length,true); b.set(text,4); return b.buffer;
}
import assert from "node:assert/strict";
const addEventListener = () => {}, S = {}, E = {panels:[]}, pnlGap = () => 6;
const window = {ticSpecHeights: () => [120,140]}, I18N = {fix: String, t: (_, v = {}) => v.prec ?? v.rt};
const M = {l:66,r:14,t:14,b:40}, PAL = ["blue"], ecss = () => "red", fz = () => 1;
const fmt = String, YT_I = "Intensity", setup = () => ({g:context,W:640,H:140});
const axes = (g,w,h,x0,x1,ymax,fmt,o) => {
  assert.equal(o.xt,"m/z"); assert.equal(o.yt,YT_I);
  return {X:x=>x,Y:y=>y};
};
const plots = [];
const drawSpec = {sticks(g,d,v) {plots.push([d.h.level,v.color,v.vis1]);}};
const context = new Proxy({}, {get: () => () => {}});
function el(tag) {
  return {tag, style:{}, addEventListener(type, fn) {this[type]=fn;}, removeEventListener(type, fn) {if (this[type] === fn) delete this[type];},
    removeAttribute(k) {delete this[k];}, setAttribute(k,v) {this[k]=v;}, append(...nodes) {this.nodes = nodes;},
    querySelector(t) {return this.nodes.find(x => x.tag === t);}, getContext: () => context,
    remove() {this.isConnected = false;}, appendChild(e) {e.isConnected = true;}};
}
const fileBase = x => x, ctl = () => {}, draw = ctl, apply = ctl, uiSave = ctl;
let frame;
const FRAME = {next: cb => {frame = cb;}};
const host = el("main"), document = {getElementById: () => host, createElement: el};
"""


@pytest.mark.skipif(not shutil.which("node"), reason="node unavailable")
def test_indexed_handoff_requires_unique_scan_and_live_selection():
    src = (Path(__file__).resolve().parents[1] / "mzlab/web/tic-provvisorio.js").read_text(encoding="utf-8")
    src = src.replace('import { createXicProv } from "./xic-provvisorio.js";', "const createXicProv = () => ({});")
    subprocess.run(["node", "--input-type=module"], check=True, text=True, input=BROWSER + src + r"""
const f={file:"sample", k:0}, survey={schema:"early_scan/1",level:1,polarity:-1,rt:1,k:47,id:"scan=4 + test",sample:0};
const product={...survey,level:2,k:48}, hand={rt:1.001,survey,product};
const calls=[], selected=[];
let reply, parent=89;
const J=url=>{const q=new URL(url,"https://local.invalid/").searchParams; calls.push(q);
  return q.get("level")==="1" ? reply : {si:0,sid:90,rt:1}};
window.DDA={get:async()=>({parent:[parent],idx:new Map([[90,0]])}),selectMs2:(_,sid,opts)=>{assert.equal(opts.auto,!product.manual); selected.push(sid);}};
function panels(){
  const c={id:1,cur:hand.rt}, s={id:2,link:1,duo:3,k:0,level:1,r0:0,r1:2,zoom:[4,8]}, p={id:3,dda:2};
  E.files=[f]; E.panels=[c,s,p]; S.sess={}; return [c,s,p];
}
const hit={si:0,sid:89,rt:1}; reply=hit;
let [c,s,p]=panels();
await resolveSurvey(c,s,f,hand);
assert.equal(calls[0].get("native"),survey.id); assert.equal(calls[0].get("sample"),"0");
assert.equal(calls[0].get("exact"),"1"); assert.equal(calls[0].get("polarity"),"-1");
assert.equal(calls[0].get("rt"),"1"); assert.equal(calls[0].has("scank"),false);
assert.equal(s.si,0); assert.equal(c.cur,1); assert.deepEqual(s.zoom,[4,8]);
assert.deepEqual(selected,[90]);
product.manual=true; [c,s,p]=panels(); await resolveSurvey(c,s,f,hand);
assert.equal(selected.pop(),90); calls.length=2;
window.MZLAB_LR={files:new Map([["sample",{nat:true}]])};
parent=88; [c,s,p]=panels(); await resolveSurvey(c,s,f,hand);
assert.equal(calls[2].get("scank"),"47"); assert.equal(calls[2].has("native"),false);
assert.deepEqual(selected,[90]);
for (const miss of [{rt:1},{si:null,sid:null,rt:null},{si:2,sid:42,rt:4},null]) {
  [c,s,p]=panels(); reply=miss; await resolveSurvey(c,s,f,hand);
  assert.equal(s.si,undefined); assert.equal(c.cur,hand.rt);
}
for (const change of [()=>c.cur=2,()=>s.si=5,()=>s.r1=4,()=>E.files=[{...f}],()=>S.sess={},()=>E.panels=[],()=>s.filt="new"]) {
  [c,s,p]=panels(); let release; reply=new Promise(r=>release=r);
  const pending=resolveSurvey(c,s,f,hand); change(); release(hit); await pending;
  assert.notEqual(s.si,0); assert.equal(s.r0,0);
}
parent=89; [c,s,p]=panels(); reply=hit; p.sid=73;
await resolveSurvey(c,s,f,hand); assert.deepEqual(selected,[90]);
""")
