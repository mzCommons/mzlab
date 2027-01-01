// @ts-strict
// @ts-noany
// Page shell: helpers shared with explore.js (classic scripts share globals), start screen, views.
const $=(/** @type {string} */ s)=>document.querySelector(s);
const fmt=(/** @type {number} */ v)=>v===0?"0":(Math.abs(v)>=1e4||Math.abs(v)<.01)?v.toExponential(1):(+v.toPrecision(3)).toString();
const css=(/** @type {string} */ n)=>getComputedStyle(document.documentElement).getPropertyValue(n).trim();
const esc=(/** @type {unknown} */ t)=>String(t).replace(/[&<>"]/g,c=>(/** @type {Record<string, string>} */ ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;"}))[c]);
// fmtFormula / fmtAdduct (subscripts, superscripts) are defined in explore.js, loaded before this script
async function api(/** @type {string} */ u){const r=await fetch(u);const j=await r.json();if(j.error)throw I18N.err(j);return j}
// an error of any shape (Error, answer of api/, text) or nothing
/** @param {unknown} [e_] */ function fail(e_){const e=/** @type {{ message?: string } | undefined} */(e_);$("#err").textContent=e?String(e.message||e):""}
// canvas resolution = device pixels x the pinch scale (a "visual" zoom on a Mac trackpad), at most 4; every canvas is redrawn when it changes
function dprNow(){const s=(window.visualViewport&&window.visualViewport.scale)||1;return Math.min(4,(devicePixelRatio||1)*s)}
{let last=dprNow(),t=0;const redo=()=>{const d=dprNow();if(Math.abs(d-last)<.01)return;last=d;if(typeof redrawAll==="function")redrawAll()};
 // browser zoom (Ctrl/Cmd +)
 const arm=()=>{try{matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener("change",()=>{redo();arm()},{once:true})}catch(_){}};arm();
 addEventListener("resize",()=>{clearTimeout(t);t=setTimeout(redo,60)});
 // pinch: after a short pause
 if(window.visualViewport)window.visualViewport.addEventListener("resize",()=>{clearTimeout(t);t=setTimeout(redo,150)})}
// layout size, not getBoundingClientRect: a panel sliding in (transizioni.js scales it) must not change the resolution
function setup(/** @type {HTMLCanvasElement} */ c){const z=typeof fz==="function"?fz():1;M.l=Math.max(Math.round(66*z),window.MARG_L||0);M.r=Math.max(14,window.MARG_R||0);M.t=Math.round(14*z);M.b=Math.round(40*z);const r={width:c.clientWidth,height:c.clientHeight},d=dprNow();c.width=Math.round(r.width*d);c.height=Math.round(r.height*d);const g=/** @type {CanvasRenderingContext2D} */ (c.getContext("2d"));g.setTransform(d,0,0,d,0,0);return{g,W:r.width,H:r.height}}
// a redraw asked only because the layout moved (window resize, workspace and panel observers: one resize drew every panel three times) is skipped while
// the canvas has the size of its last drawing (p._sz, written by draw in grafici.js; a draw that did not paint, e.g. on a hidden canvas, clears it)
function sizeKey(/** @type {Bag} */ p){return p.cv.clientWidth+"x"+p.cv.clientHeight+"@"+dprNow()+"/"+(typeof fz==="function"?fz():1)}
function drawSized(/** @type {Bag} */ p){return p._sz===sizeKey(p)?undefined:draw(p)}
function nice(/** @type {number} */ a,/** @type {number} */ b,/** @type {number} */ n){const s=(b-a)/n,p=Math.pow(10,Math.floor(Math.log10(s))),m=s/p,st=(m<1.5?1:m<3?2:m<7?5:10)*p,o=[];for(let t=Math.ceil(a/st)*st;t<=b+1e-9;t+=st)o.push(+t.toFixed(10));return o}
function smooth(/** @type {number[]} */ y,/** @type {number} */ k){if(!k)return y;const n=y.length,o=new Array(n);for(let i=0;i<n;i++){const v=y[i],a=i?y[i-1]??v:v,c=i<n-1?y[i+1]??v:v;o[i]=(a+2*v+c)/4}return o}
const M={l:66,r:14,t:14,b:40};   // plot margins (px): room for tick labels and axis titles

async function init(){try{await window.scriptsListed;await bootSession();await Promise.all(E.panels.map((/** @type {{ ready?: unknown }} */ p)=>p.ready).filter(Boolean)).catch(()=>{});
  const d=await api("api/state");fail();window.qqReady=true;if(typeof AVVIO!=="undefined")AVVIO.segnaPronto();if(window.ldClearBootTimer)window.ldClearBootTimer();setTimeout(prefetchIdle,3000);if(typeof loadScript==="function"){loadScript("leggera.js").catch(()=>{});loadScript("print-page.js").catch(()=>{})}const hasSess=!!(d.app||S.sess);if(typeof AVVIO!=="undefined")AVVIO.segnaSessione(!!S.sess);$("#newrun").hidden=!hasSess;if(!S.sess){if(d.files?.length)await nbEnsure();showStart(d)}else{if(typeof AVVIO!=="undefined")AVVIO.rimuoviScheletro();restoreRows(d);applyView();if(window.QQRESET)QQRESET.remind()}if(window.BARRA)BARRA.init()}catch(e){fail(e);if(typeof AVVIO!=="undefined")AVVIO.segnaFallito(e)}finally{if(!$("#loading").hidden)loading(false)}}

// ------------------------------------------------------------------ views: Dati (landing, loading table or panels), Disegno
let _addY=/** @type {number | null} */ (null),_wasAdd=false;
const navOn=()=>document.querySelectorAll("#nav button").forEach(b=>{const on=b.dataset.v===S.view;b.classList.toggle("on",on);if(on)b.setAttribute("aria-current","page");else b.removeAttribute("aria-current")});
function applyView(){const v=S.view,d=v==="data";
  // the scroll of the data view, kept for the way back to the work (backToWork)
  if(S.adding&&!_wasAdd)_addY=window.scrollY;_wasAdd=!!S.adding;
  const op=!!S.opening;$("#v-data").hidden=v!=="data"&&v!=="flow";syncWork();openingView(op);
  if(window.BARRA){if(d&&S.sess&&!S.adding)BARRA.dockCalc(true);else BARRA.dockCalc(false);}
  $("#v-draw").hidden=v!=="draw";document.documentElement.classList.toggle("in-draw",v==="draw");document.documentElement.classList.toggle("in-flow",v==="flow");
  navOn();
  // one title per view (WCAG 2.4.2)
  // tool tabs (Flow, Tabui, ...) carry their own name on the nav button
  { const tb=document.querySelector('#nav button[data-v="'+v+'"]'),tn=tb&&tb.dataset.tname,T=(v==="data"?I18N.t("app.title",{app:window.APP_NAME||""}):(tn||I18N.t("nav.draw"))+" · "+(window.APP_NAME||"")); if(document.title!==T)document.title=T; }
  document.dispatchEvent(new CustomEvent("tpview",{detail:{view:v}}))}
// the header stays in view (sticky): --hh is its real height (it can wrap on a narrow window), used by the file list, the full-screen panel and the scrolls to a panel
{const hd=document.querySelector("header"),hh=()=>{hd.style.minHeight="0";const h=Math.ceil(hd.getBoundingClientRect().height);hd.style.minHeight=h+"px";document.documentElement.style.setProperty("--hh",h+"px");hd.classList.toggle("scrolled",scrollY>4)};
 hh();addEventListener("scroll",()=>hd.classList.toggle("scrolled",scrollY>4),{passive:true});addEventListener("resize",hh);new ResizeObserver(hh).observe(hd)}
window.hdrH=()=>document.querySelector("header").offsetHeight+(window.PBAR?PBAR.height():0);
// Back and Forward walk through the views
/** @param {boolean} [fromHistory] */ function setView(/** @type {string} */ v,fromHistory){STATO.vista(v,"view");applyView();if(!fromHistory&&VIEW_HASH[v]&&location.hash!=="#/"+VIEW_HASH[v])history.pushState(null,"","#/"+VIEW_HASH[v]);}
document.querySelectorAll("#nav button:not([data-late])").forEach(b=>b.onclick=()=>setView(b.dataset.v));
// Back/Forward and typed addresses: the view follows the hash
{const follow=()=>{const v=hashView()||"data";if(v!==S.view)setView(v,true)};addEventListener("popstate",follow);addEventListener("hashchange",follow)}   // a typed or pasted address fires both or only one, depending on the browser
// a direct address shows its view at once, without waiting for the engine (the loading veil stays until the program is ready)
if(S.view!=="data"){$("#v-draw").hidden=S.view!=="draw";document.documentElement.classList.toggle("in-draw",S.view==="draw");document.documentElement.classList.toggle("in-flow",S.view==="flow");navOn()}

// ------------------------------------------------------------------ start screen: upload, check times and types, open
const sz=(/** @type {number | null | undefined} */ b)=>b==null?"—":b>1e6?(b/1e6).toFixed(1)+" MB":Math.max(1,Math.round(b/1e3))+" kB";
/** @param {unknown} [body] @param {BodyInit} [raw] */ async function post(/** @type {string} */ u,body,raw){const r=await fetch(u,{method:"POST",body:raw??JSON.stringify(body||{})});const j=await r.json();if(j.error)throw I18N.err(j);return j}
// concentration units: key -> [label, factor to mg/L, or to mol/L for the molar ones: concIn never mixes the two]; the names carry the unit (std_0.5ppm), the table shows the one chosen in its header
const CU=/** @type {Record<string, [string, number]>} */ ({mgl:["mg/L",1],ugl:["µg/L",1e-3],ngl:["ng/L",1e-6],gl:["g/L",1e3],nm:["nM",1e-9],um:["µM",1e-6],mm:["mM",1e-3]});
ST.unit="mgl";
const roundc=(/** @type {number | string | null | undefined} */ v)=>v==null?null:+(+v).toPrecision(6);
// concentration exists only for standards (in an MRM experiment they feed the calibration line)
const isCal=(/** @type {FileRiga} */ f)=>f.type==="standard";
// a concentration in the unit of the table: null when its unit is not known or cannot be converted (never taken as the one of the table), as it is when it has none
const inTableUnit=(/** @type {number} */ v,/** @type {unknown} */ u)=>roundc(u?concIn(v,u,CU[ST.unit][0]):v);
const concNamed=(/** @type {FileRiga} */ f)=>f.conc!=null&&(f.kind==="mrm"||isCal(f)),concFrom=(/** @type {FileRiga} */ f)=>concNamed(f)?inTableUnit(f.conc,f.cunit):null;const FILETAB=RUOLI.coalesce(()=>{sortFiles();renderFiles()},()=>RUOLI.propose(()=>ST.files).then((/** @type {unknown} */ c)=>{if(c){OPENNOW.sync();sortFiles();renderFiles()}}));
function mergeFiles(/** @type {FileRiga[]} */ list,/** @type {boolean} */ defer=false){const old=Object.fromEntries(ST.files.map((/** @type {FileRiga} */ f)=>[f.name,f]));
  ST.files=list.map(f=>{const o=old[f.name],type=o?o.type:f.type,conc=o?o.conc:concFrom(f),time=type==="blank"?null:o?o.time:f.time;return {...TIPOF.apply(f,f.name),time,type,conc,use:o?o.use:true,
    // gC: concentration read from the name (yellow in the table until the student edits or confirms them)
    gC:o?o.gC:conc!=null||!!altFrom(f),alt:o?o.alt:altFrom(f),role:o&&o.role,prop:o&&o.prop,ed:o&&o.ed,kept:o&&o.kept,tc:o&&o.tc,ugrp:o?o.ugrp:(typeof E!=="undefined"?E.files.find((/** @type {FileAperto} */ g)=>!g.gone&&g.ugrp&&g.file.split("#")[0]===f.name)?.ugrp:undefined)}});
  askUnits(ST.files.filter((/** @type {FileRiga} */ f)=>!old[f.name]));
  if(typeof CONV!=="undefined")CONV.forget(Object.keys(old).filter(n=>!ST.files.some((/** @type {FileRiga} */ f)=>f.name===n)));
  if(list.some(f=>!old[f.name]))hrMixPreselect();
  // roles and times proposed from the names by the engine (samples/1)
  if(defer)FILETAB.soon();else FILETAB.flush(true)}
// low- and high-resolution files cannot be opened together: the world of the session is the world of the first file read (OPENNOW); before it, the most numerous world is preselected
const ofWorld=(/** @type {FileRiga} */ f)=>f.kind in GORD&&!ESP.traces(f);      // a file with only detector traces has no resolution: it goes with both
const hrMixCount=()=>{const l=ST.files.filter(ofWorld);return {lr:l.filter((/** @type {FileRiga} */ f)=>!f.hr).length,hr:l.filter((/** @type {FileRiga} */ f)=>f.hr).length,onLr:l.filter((/** @type {FileRiga} */ f)=>f.use&&!f.hr).length,onHr:l.filter((/** @type {FileRiga} */ f)=>f.use&&f.hr).length}};
const hrMixed=()=>{const c=hrMixCount();return c.onLr>0&&c.onHr>0};
function hrMixPick(/** @type {boolean} */ hr){ST.files.forEach((/** @type {FileRiga} */ f)=>{if(ofWorld(f))f.use=!!f.hr===hr})}
function hrMixPreselect(){if(!hrMixed()||OPENNOW.world()!==null)return;const c=hrMixCount();hrMixPick(c.onHr>c.onLr)}
// order of the table: experiment (Full Scan, MS2, MRM, the rest), then blank, standards, samples; inside each, the rule of ordine.js (time, else concentration, else natural name)
const GORD=/** @type {Record<string, number>} */ ({full:0,ms2:1,mrm:2,infusion:3,trace:5}),TYPORD=/** @type {Record<string, number>} */ ({blank:0,standard:1,sample:2});
// groups of the table: low resolution first, then high resolution (f.hr, from the engine); a file with several parts (Full Scan + MS2: DDA/IDA) has a group of its own, never the one of its MS2 part
const loadGrp=(/** @type {FileRiga} */ f)=>{const b=GORD[f.kind];if(b==null)return {o:30,key:"other"};const mx=!!(f.mixed&&f.mixed.length>1),hr=!!f.hr;return {o:(hr?10:0)+(mx?4:b),key:(hr?"hr:":"lr:")+(mx?"mix:"+mixedText(f.mixed):f.kind)}};
function sortFiles(){const c=fileComparator(ST.files,(/** @type {FileRiga} */ f)=>f.conc==null?null:f.conc*CU[ST.unit][1]);const mo=new Map((ST.order||[]).map((/** @type {string} */ n,/** @type {number} */ i)=>/** @type {[string, number]} */ ([n,i])));ST.files.sort((/** @type {FileRiga} */ a,/** @type {FileRiga} */ b)=>{const p=mo.get(a.name),q=mo.get(b.name);if(p!=null||q!=null)return p==null?1:q==null?-1:p-q;const x=loadGrp(a),y=loadGrp(b);return x.o-y.o||(x.key<y.key?-1:x.key>y.key?1:0)||TYPORD[a.type]-TYPORD[b.type]||c(a,b)})}
// the formats of instrument methods the program reads TODAY (one line per format)
const METHOD_FORMATS=[{ext:".dam",maker:"SCIEX"},{ext:".exp",maker:"Waters"},{ext:".lcm",maker:"Shimadzu"}];
const isMethodFile=(/** @type {string} */ name)=>METHOD_FORMATS.some(x=>name.toLowerCase().endsWith(x.ext));
// each method is a chip «Method: name» with ×; the method goes with the data file of the same base name, else with the selected file (api.method)
function renderMethods(){const el=$("#mlist");
  el.innerHTML=ST.methods.map((/** @type {{ name: string, info?: { key?: string, params?: unknown }, size: number }} */ m,/** @type {number} */ i)=>`<span class="chip"><span>${I18N.t("load.method.chip",{name:esc(m.name)})}</span> <span class="muted sm">${esc(m.info&&m.info.key?I18N.t(m.info.key,m.info.params):"")} · ${sz(m.size)}</span> <button type="button" data-mrm="${i}" aria-label="${esc(I18N.t("load.method.remove",{name:m.name}))}" title="${esc(I18N.t("load.method.remove",{name:m.name}))}">&times;</button></span>`).join("");
  el.querySelectorAll("[data-mrm]").forEach((/** @type {ElementoDati} */ b)=>b.onclick=async()=>{try{const j=await post("api/remove",{name:ST.methods[+b.dataset.mrm].name});mergeFiles(j.files);ST.methods=j.methods||[];renderMethods()}catch(e){fail(e)}})}
// why a sample of a pair has nothing (or little) to show: name -> "empty" | "inferred" (its text is the tooltip of the experiment cell)
const WHY=/** @type {Map<string, string>} */ (new Map()),whyText=(/** @type {string} */ n)=>{const w=WHY.get(n);return w?I18N.t(w==="empty"?"warn.wiff.emptySample":"warn.wiff.inferredSample"):""};
const EXPN=/** @type {Record<string, string>} */ ({full:"Full Scan",ms2:"MS2 (Product Ion)",mrm:"MRM",infusion:I18N.t("inf.name")}),expn=(/** @type {string} */ k,/** @type {FileRiga | undefined} */ f)=>window.SIMUI&&SIMUI.cell(f,k)||(k==="empty"?I18N.t("load.exp.empty"):k==="trace"?I18N.t(`files.mode.${f&&modeOf(f)||"analog"}`):EXPN[k]||k),expWhy=(/** @type {FileRiga} */ f,/** @type {string} */ h)=>{const w=whyText(f.name);return w?h.replace(/^<(\w+)/,`<$1 title="${esc(w)}"`)+(WHY.get(f.name)==="empty"?`<div class="muted sm">${esc(w)}</div>`:""):h};
// Full Scan + MS2 = DDA, or the mode of the engine (DIA, PRM) once the file was open, as in the side list; polarities and precursor counts are not shown
const MS2_MODE=/** @type {Map<string, string>} */ (new Map()),ms2Word=(/** @type {string} */ n)=>{const g=E.files.find((/** @type {any} */ x)=>!x.gone&&fileBase(x.file)===n&&["dia","prm","dda"].includes(modeOf(x)));if(g)MS2_MODE.set(n,modeOf(g));return I18N.t(`files.mode.${MS2_MODE.get(n)||"dda"}`)};
const mixedText=(/** @type {{ name: string }[]} */ m,file="")=>{const ns=/** @type {string[]} */ ([]);for(const p of m){const n=p.name==="MS2"&&ns.includes("Full Scan")?ms2Word(file):p.name;if(!ns.includes(n))ns.push(n)}return ns.join(" + ")};
// the experiment type is a plain menu of the types with the current one selected (the detected one unless the user picked another, remembered per file); the detection reason is the tooltip
const expSel=(/** @type {FileRiga} */ f,/** @type {string} */ attr,/** @type {string | null | undefined} */ cur,/** @type {string} */ auto,/** @type {string} */ tip)=>`<select ${attr} data-auto="${esc(auto)}" class="sm" aria-label="${I18N.t("load.table.experiment")} ${esc(f.name)}" title="${esc(tip)}">${TIPOF.KINDS.map((/** @type {string} */ k)=>`<option value="${k}" ${k===(cur||auto)?"selected":""}>${expn(k,f)}</option>`).join("")}</select>`;
const expCell0=(/** @type {FileRiga} */ f)=>f.kind&&f.mixed&&f.mixed.length?`<b>${esc(mixedText(f.mixed,f.name))}</b>`:f.kind in GORD&&!ESP.traces(f)?expSel(f,`data-exp="${esc(f.name)}"`,TIPOF.manual(f.name),f.kindAuto||f.kind,TIPOF.why(f))+(f.polarity==="mixed"?` <span class="muted sm">${I18N.t("load.exp.polMixed")}</span>`:""):f.kind?`<b>${expn(f.kind,f)}</b>`:`<span class="muted">${I18N.t("load.exp.unread")}</span>`;
const expCell=(/** @type {FileRiga} */ f)=>expWhy(f,expCell0(f));
// the types of the files change in place (table, viewer, XIC button) and the table is sorted again
// the loading table follows the Files panel (rename, delete, group, role, experiment), repainted unless the student is typing in it; roles, times and concentrations of the open files go into the rows first: one source of truth
/** The open file of each row, by the name of the row: the first part of a file with several ("x.mzML#MS1"). */
const openRows=()=>new Map(SAMPLES.files().reverse().map((/** @type {any} */ g)=>[g.file.split("#")[0],g]));
// the open files with one unit give it to the table (a saved session, an undone change)
function pullOpen(){const open=openRows(),us=new Set([...open.values()].filter(g=>g.conc!=null).map(g=>g.cunit)),uk=Object.keys(CU).find(k=>us.size===1&&us.has(CU[k][0]));if(uk&&uk!==ST.unit&&!unitKept(open))unitTo(uk);for(const f of ST.files){const g=open.get(f.name);if(!g||OPENNOW.opening(f.name))continue;RUOLI.setRole(f,SAMPLES.kindOf(g));f.ser=g.cx?.series??f.ser;if(RUOLI.timed(f))f.time=g.time??null;
    if(isCal(f)&&g.conc!=null)rowConc(f,g.conc,g.cunit)}}
document.addEventListener("filelist",()=>{const el=$("#flist");if(!el||el.contains(document.activeElement))return;pullOpen();if(UPBUSY>0||OPENNOW.busy()>0)FILETAB.soon();else renderFiles()});      // while files arrive the table keeps the pace of FILETAB
function expSet(/** @type {string[]} */ names,/** @type {string | null | undefined} */ kind){names.forEach(n=>TIPOF.set(n,kind||null));ST.files.forEach((/** @type {FileRiga} */ f)=>{if(names.includes(f.name))Object.assign(f,TIPOF.apply(f,f.name))});TIPOF.viewer(names);CONVROWS.thaw();sortFiles();renderFiles()}
function renderFiles(){if(window.GROUPSTAB&&GROUPSTAB.pre())return;if(CAMPI.hold($("#flist"),renderFiles))return false;const F=ST.files,drawn=F.slice(),el=$("#flist"),samples=openRows();
  const xh=(/** @type {string} */ h)=>window.COLS?COLS.head(h):h,xr=(/** @type {FileRiga} */ f,/** @type {string} */ h)=>window.COLS?COLS.row(f,h):h,hasCal=F.some((/** @type {FileRiga} */ f)=>f.use&&(isCal(f)||(f.conc!=null&&f.conc!==""))),tu=tunitGet(),tuSel=`<select id="tunit" title="${I18N.t("load.table.tunit.title")}" aria-label="${I18N.t("load.table.tunit.title")}">${Object.keys(TIME_UNITS).map(k=>`<option value="${k}" ${k===tu?"selected":""}>${tunitLabel(k)}</option>`).join("")}</select>`,unitSel=`<select id="cunit" title="${I18N.t("load.table.unit.title")}">${Object.entries(CU).map(([k,v])=>`<option value="${k}" ${k===ST.unit?"selected":""}>${v[0]}</option>`).join("")}</select>`;
  const xc=window.COLS?COLS.n():0,serOn=RUOLI.seriesOn(F),ordered=!!window.COLS&&COLS.ordered(),showTime=window.COLS?COLS.timeShown(F.some((/** @type {FileRiga} */ f)=>f.time!=null)):F.some((/** @type {FileRiga} */ f)=>f.time!=null),ncol=6+(ordered?1:0)+(showTime?1:0)+(hasCal?1:0)+xc,GUESS=` title="${I18N.t("load.guess.title")}"`;
  let rows="";
  const ents=/** @type {{ f: FileRiga, i: number, h: string }[]} */ ([]);F.map((/** @type {FileRiga} */ f,/** @type {number} */ i)=>({f,i})).sort((/** @type {{ f: FileRiga }} */ a,/** @type {{ f: FileRiga }} */ b)=>CONVROWS.rank(a.f.name)-CONVROWS.rank(b.f.name)).forEach((/** @type {{ f: FileRiga, i: number }} */ {f,i})=>{
    ents.push({f,i,h:xr(f,`<tr data-grp="${loadGrp(f).key}"><td><input type="checkbox" data-i="${i}" data-k="use" ${f.use?"checked":""}></td><td><span class="ldname" title="${esc(f.name)}">${OPENNOW.isOpen(f.name)?`<button type="button" class="lnk" data-open="${esc(f.name)}" aria-label="${esc(I18N.t("load.table.open",{name:f.name}))}">${esc(noExt(f.name))}</button>`:esc(noExt(f.name))}</span>${f.hr?` <span class="muted sm">${I18N.t("load.row.hr")}</span>`:""}${CONVQ.label(f.name)?` <span class="muted sm" data-cvq="${esc(f.name)}">${esc(CONVQ.label(f.name))}</span>`:""} ${typeof polSign==="function"?polSign(f,F):""}</td><td>${expCell(f)}${RUOLI.series(f,i,serOn,samples.get(f.name)?.cx?.series)}</td>`+
   RUOLI.roleCell(f,i)+(showTime?RUOLI.timeCell(f,i,tu):"")+
   (hasCal?(isCal(f)?`<td class="num"><input type="text" inputmode="decimal" autocomplete="off" style="width:90px" data-i="${i}" data-k="conc" aria-label="${I18N.t("load.table.conc")} ${esc(f.name)}" value="${f.conc??""}" ${f.conc==null&&f.alt?`class="guess" placeholder="${esc(f.alt.join(" "))}" title="${esc(I18N.t("load.unit.other",{conc:f.alt.join(" "),unit:CU[ST.unit][0]}))}"`:f.conc==null&&f.cunit==="?"?`class="guess" placeholder="${I18N.t("load.unit.ask")}" title="${I18N.t("load.unit.title")}"`:f.gC&&f.conc!=null?`class="guess"${GUESS}`:`title="${I18N.t("load.table.concStd.title")}"`}></td>`:f.type==="blank"?`<td class="num"><input type="text" disabled aria-label="${I18N.t("load.table.conc")} ${esc(f.name)}" style="width:90px" data-i="${i}" data-k="conc" value=""></td>`:"<td></td>"):"")+
   `<td class="num muted">${sz(f.size)}</td><td style="white-space:nowrap">${CONV.has(f.name)?`<button type="button" class="sec sm dlic" data-dl="${esc(f.name)}" aria-haspopup="menu" aria-label="${I18N.t("conv.dl")}" title="${I18N.t("conv.dl.title")}">${CONV.ICON}</button> `:""}<button data-rm="${i}" title="${esc(I18N.t("files.row.remove",{name:f.name}))}" aria-label="${esc(I18N.t("files.row.remove",{name:f.name}))}">&times;</button></td></tr>`)})});
  if(window.COLS)COLS.orderTimes(ents,showTime);
  const R=window.GROUPSTAB?GROUPSTAB.rows(ents,ncol):ents.map(x=>x.h);
  // above 500 rows the body comes in chunks of 200 per frame (1000 rows in one go cost 150 ms); the handlers are wired once the last chunk is in
  const tok=FILECHUNK.t={},big=R.length>500;rows=(big?R.slice(0,200):R).join("");
  const head=F.length?`<p class="sm samphead"><b>${F.length===1?I18N.t("load.samples.one"):I18N.t("load.samples.head",{n:F.length})}</b> ${window.COLS?COLS.button():""}</p>`:"";
  // the columns, the unit menus and the buttons over the table are there from the first row (CONVROWS.table, tools): the phases of the loading move nothing
  el.innerHTML=(F.length?`<div class="samptool">${head}${CONVROWS.tools()}</div>`+CONVROWS.table(xh(`<tr><th></th><th scope="col">${I18N.t("load.table.file")}</th><th scope="col">${I18N.t("load.table.experiment")}</th><th scope="col">${I18N.t("load.table.type")}</th>${showTime?window.COLS?COLS.timeHead(tuSel):`<th scope="col" class="num">${I18N.t("load.table.time.col")} ${tuSel}</th>`:""}${hasCal?`<th scope="col" class="num">${I18N.t("load.table.conc")} ${unitSel}</th>`:""}<th scope="col" class="num">${I18N.t("load.table.size")}</th><th></th></tr>`),rows,hasCal,xc,showTime,ordered):"")+CONVROWS.summary();
  if(big){let at=200;const more=()=>{if(FILECHUNK.t!==tok)return;const tb=el.querySelector("tbody");if(tb)tb.insertAdjacentHTML("beforeend",R.slice(at,at+200).join(""));at+=200;if(at<R.length)FRAME.next(more);else wireFiles(el,F,drawn)};FRAME.next(more)}else wireFiles(el,F,drawn);
  UPROWS.paint();syncWork()}
const FILECHUNK={t:{}};
// «Remove all files» of the toolbar: asks once, then removes them like the list's menu does (lista-file.js: one «Removed · Undo» entry takes them all back)
async function confirmRemoveAll(){const n=E.files.filter((/** @type {FileAperto} */ f)=>!f.gone).length+unopenedRows().length;if(n&&await yesno(I18N.t("load.table.removeAll.ask",{n})))removeAllFiles()}
function wireFiles(/** @type {HTMLElement} */ el,/** @type {FileRiga[]} */ F,/** @type {FileRiga[]} */ D){ // D: the rows as drawn (data-i), F is sorted in place
  CONVROWS.wire(el);if(window.COLS)COLS.wire(el);else if(F.length){loadScript("columns-samples.js").then(renderFiles);loadScript("file-tones.js")}if(window.GROUPSTAB)GROUPSTAB.wire(el);else if(F.length)loadScript("groups-tab.js").then(renderFiles);if(window.SAMPCONF)SAMPCONF.wire(el,D);else if(F.length>1)loadScript("samples-conflicts.js").then(()=>{if(ST.files===F)SAMPCONF.wire(el,D)});
  el.querySelectorAll("[data-open]").forEach((/** @type {ElementoDati} */ b)=>b.onclick=()=>soloFile(E.files.find((/** @type {FileAperto} */ x)=>!x.gone&&x.file.split("#")[0]===b.dataset.open)));
  el.querySelectorAll("[data-exp]").forEach((/** @type {CampoDati} */ x)=>x.onchange=()=>expSet([x.dataset.exp],x.value===x.dataset.auto?null:x.value));
  el.querySelectorAll("[data-k]").forEach((/** @type {CampoDati} */ x)=>{
    const f=/** @type {any} */(x)._f=D[+x.dataset.i];x.onchange=()=>{const k=x.dataset.k,keep=document.activeElement===x?{name:f.name,k}:null;let v=x.value;
      if(k==="time"||k==="conc"){const dk=k==="time"&&RUOLI.roleOf(f)==="dark",n=parseDecimal(x.value,dk);v=k==="time"?timeStored(n,tunitGet()):n;
        if(v!=null&&!Number.isFinite(v)){if(x.hasAttribute("aria-invalid"))return;
        const error=document.createElement("div");error.id="sample-error-"+k+"-"+x.dataset.i;error.setAttribute("role","alert");error.textContent=I18N.t("load.table.num.bad");x.after(error)
        x.setAttribute("aria-invalid","true");x.setAttribute("aria-describedby",error.id);x.classList.add("bad");return}x.removeAttribute("aria-invalid");if(dk)v=darkTime(v)}
      if(k==="type"){f.ed=1;f.gR=false;RUOLI.setRole(f,x.value)}else f[k]=k==="use"?x.checked:v;if(k==="time"){f.gT=false;f.tc=1}if(k==="ser"){f.ser=String(v).trim();f.sed=1}
      if(k==="conc"){f.gC=false;f.alt=null}
      if(k==="type"){if(isCal(f)&&f.conc==null){f.conc=concFrom(f);f.alt=altFrom(f);f.gC=f.conc!=null||!!f.alt}if(!isCal(f)){f.conc=f.alt=null;f.gC=false}}
      // the table is sorted again when a value is committed (change/blur/Enter), never while typing. A change caused by leaving the field (click on another field, Tab) is applied
      // once the focus has moved (a browser may fire the change before the mousedown moves it, so this is always deferred), and the focus goes back to the field that received it: the rebuilt table must not swallow the click
      const go=()=>{let at;const a=/** @type {HTMLElement} */(document.activeElement),ok=a&&el.contains(a),nk=/** @type {{ name: string, k?: string, rm?: number, at?: string } | null} */ (ok&&a.dataset.k?{name:/** @type {any} */(a)._f.name,k:a.dataset.k}:ok&&a.dataset.rm?{name:/** @type {any} */(a)._f.name,rm:1}:ok&&(at=["mv","dl","open","exp"].find(q=>a.dataset[q]))?{name:a.dataset[at],at}:keep);
        // the open files take the edit AFTER the focus is read: their refresh rebuilds this table, and a rebuild before the read loses the field under the click
        if(k==="use")OPENNOW.tick(f,x.checked);else OPENNOW.edit(f);CONVROWS.thaw();sortFiles();if(renderFiles()===false)return;
        if(nk){const i=F.findIndex((/** @type {FileRiga} */ q)=>q.name===nk.name),b=el.querySelector(nk.rm?`[data-rm="${i}"]`:nk.at?`[data-${nk.at}="${CSS.escape(nk.name)}"]`:`[data-i="${i}"][data-k="${nk.k}"]`);if(b){b.focus();if(b.type==="text")b.setSelectionRange(b.value.length,b.value.length)}}};
      setTimeout(go,0)};
    if(x.dataset.k==="conc")x.addEventListener("keydown",(/** @type {KeyboardEvent} */ e)=>{if(e.key==="Enter"){f.gC=false;x.classList.remove("guess");x.title="";modeNote()}})});
  el.querySelectorAll("[data-dl]").forEach((/** @type {ElementoDati} */ b)=>b.onclick=()=>CONV.menu(b,b.dataset.dl||null));const npc=$("#cvcomp");if(npc)npc.onchange=()=>{CONV.compression=npc.value;CONV.paintSizes();const e=$("#cvest");if(e)e.textContent=CONV.estimate()};const nbs=$("#cvnameby");if(nbs)nbs.onchange=()=>CONV.setNameBy(nbs.value);const adv=$("#advconv");if(adv){const dm=()=>{if(adv.open&&(/** @type {any} */(window).CONVDAD||E.files.some((/** @type {any} */ f)=>f&&!f.gone&&f.pda)))loadScript("m:conv-dad.js").then(()=>/** @type {any} */(window).CONVDAD.mount(CONV)).catch(()=>{})};adv.ontoggle=dm;dm()}if(CONV.nameBy==="sample")CONV.syncNames();const dla=$("#dlall");if(dla)dla.onclick=()=>CONV.menu(dla,null);const rma=$("#rmall");if(rma)rma.onclick=confirmRemoveAll;const sva=$("#saveall");if(sva)sva.onclick=()=>CONVQ.saveAll();
  const tuEl=$("#tunit");if(tuEl)tuEl.onchange=()=>{tunitSet(tuEl.value);renderFiles();if(typeof renderFileList==="function"&&E.files.length)renderFileList()};
  const cu=$("#cunit");if(cu)cu.onchange=()=>{unitTo(cu.value,true);ST.picked=1;OPENNOW.unit();renderFiles()};
  el.querySelectorAll("[data-rm]").forEach((/** @type {ElementoDati} */ b)=>{const f=/** @type {any} */(b)._f=D[+b.dataset.rm];b.onclick=async()=>{try{
    // in the browser the table × is the side panel ×: same take / Undo / free and the same re-indexing of the panels
    if(window.MZLAB_BROWSER){removeSourceRow(f);return}
    const j=await post("api/remove",{name:f.name});mergeFiles(j.files)}catch(e){fail(e)}}});modeNote()}
function hrMixNote(){const n=$("#hrmix");if(!n)return;const c=hrMixCount(),w=OPENNOW.world(),L=$("#hrmix-lr"),H=$("#hrmix-hr");n.hidden=!(c.lr>0&&c.hr>0);if(n.hidden)return;
  if(w===null){$("#hrmix-t").textContent=I18N.t("load.hrmix.note");L.textContent=I18N.t("load.hrmix.lr",{n:c.lr});H.textContent=I18N.t("load.hrmix.hr",{n:c.hr});L.hidden=H.hidden=false;
    L.setAttribute("aria-pressed",String(c.onLr>0&&c.onHr===0));H.setAttribute("aria-pressed",String(c.onHr>0&&c.onLr===0));return}
  $("#hrmix-t").textContent=I18N.t(w?"load.hrmix.asideLr":"load.hrmix.asideHr",{n:w?c.lr:c.hr});L.hidden=!w;H.hidden=w;(w?L:H).textContent=I18N.t(w?"load.hrmix.toLr":"load.hrmix.toHr");L.removeAttribute("aria-pressed");H.removeAttribute("aria-pressed")}
function modeNote(){hrMixNote();const h=$("#hrnote");if(h){h.hidden=!ST.files.some((/** @type {FileRiga} */ f)=>f.use&&f.hr_profile);if(h.hidden)h.removeAttribute("open")}const m=$("#modenote");if(!m)return;const u=ST.files.filter((/** @type {FileRiga} */ f)=>f.use&&["full","ms2"].includes(f.kind)),has=(/** @type {string} */ x)=>u.some((/** @type {FileRiga} */ f)=>f.spectrum_mode===x||f.spectrum_mode==="mixed");m.hidden=!(has("profile")&&has("centroid"))}
// a file of the table that can be opened (an mzML with no data cannot)
const usable=(/** @type {FileRiga} */ f)=>f.use&&f.kind in GORD;
// names of the files that could not be read: mzFinder warns that they are missing from its series
// the progress of each file being loaded: one listener for all of them (one each cost 100 calls per message with 100 files)
const IDXTELL=/** @type {Map<string, (e: Event) => void>} */(new Map());addEventListener("mzlab-index",e=>IDXTELL.get(/** @type {CustomEvent} */(e).detail.name)?.(e));
let UPBUSY=0;const LOADFAIL=window.MZLAB_LOADFAIL=new Set(),LOADWHY=window.MZLAB_LOADWHY=new Map();      // LOADWHY: name -> what Data said of it, for Flow (flow-fix.js)
// hook for a progress bar on the loading screen: loadingStato("phase", 40) shows the phase and 40 % in place of the phrase, loadingStato(null) gives the phrases back
/** @param {number | null} [pct] */ function loadingStato(/** @type {string | null} */ text,pct){ldMsg=text?{text,pct:pct==null?null:pct}:null;ldRefresh()}
const IDLE=/** @type {((v?: unknown) => void)[]} */ ([]);
const idle=()=>UPBUSY>0?new Promise(ok=>IDLE.push(ok)):Promise.resolve();
// sends a file and returns the JSON answer (progress callback: loaded, total); in the browser version there is no network: it goes to the worker
const sendFile=(/** @type {string} */ url,/** @type {Blob} */ f,/** @type {(loaded: number, total: number) => void} */ onp)=>window.MZLAB_BROWSER?fetch(url,{method:"POST",body:f}).then(r=>{onp(1,1);return r.json()}):new Promise((ok,ko)=>{const x=new XMLHttpRequest();x.open("POST",url);
  x.upload.onprogress=e=>{if(e.lengthComputable)onp(e.loaded,e.total)};x.onload=()=>{let j={};try{j=JSON.parse(x.responseText)}catch(_){}ok(j)};x.onerror=()=>ko(new Error(I18N.t("err.upload.network")));x.send(f)});
const DEMO_SETS=/** @type {Record<string, string[]>} */ ({full:[0,5,10,15,30].map(t=>`FullScan-${t}min.mzML`),ms2:[15,60].map(t=>`MS2-${t}min.mzML`),mrm:[...["0.6","2.4","7.2","18"].map(c=>`MRM-Std-${c}ppm.mzML`),...[0,5,10,15,30].map(t=>`MRM-Sample-${t}min.mzML`)],hrms:[0,10].map(t=>`HRMS-${t}min.mzML`),gc:["GC-EI.mzML"]});
(()=>{if(!$("#demo"))return;const ch=$("#demochoice"),b=$("#demobtn");
 // Only the chosen set downloads. Its rows appear immediately in the file list.
 const setOpen=(/** @type {boolean} */ on)=>{ch.hidden=!on;ch.style.display=on?"flex":"none";b.setAttribute("aria-expanded",on?"true":"false")};
 b.onclick=()=>setOpen(ch.hidden);
 ch.querySelectorAll("[data-demo]").forEach((/** @type {ElementoDati} */ o)=>o.onclick=async()=>{
   const focused=document.activeElement===o;setOpen(false);b.disabled=true;
   let failed;try{failed=await upload([],"data",DEMO_SETS[o.dataset.demo])===false}finally{b.disabled=false}
   if(failed&&focused&&document.activeElement===document.body)b.focus()})})();
// full screen of the whole app (Fullscreen API; the button stays hidden where the browser has none, e.g. iPhone)
(()=>{const b=$("#fs-btn"),de=document.documentElement;if(!b)return;if(!de.requestFullscreen||!document.exitFullscreen||document.fullscreenEnabled===false){b.hidden=true;return}
  const sync=()=>{const on=!!document.fullscreenElement,k=on?"header.fullscreen.exit":"header.fullscreen";b.setAttribute("aria-pressed",on);b.querySelector(".fs-in").hidden=on;b.querySelector(".fs-out").hidden=!on;const label=I18N.t(k);
    if(b.hasAttribute("data-tip"))b.dataset.tip=label;else b.title=label;
    b.setAttribute("aria-label",label);b.dataset.i18nTitle=b.dataset.i18nAriaLabel=k};
  b.onclick=async()=>{
    try {
      if(document.fullscreenElement) await document.exitFullscreen();
      else await de.requestFullscreen({navigationUI:"hide"});
    } catch { sync(); window.toast(I18N.t("header.fullscreen.failed")); }
  };
  document.addEventListener("fullscreenchange",sync);sync()})();
// a Thermo .raw is read as it is by the Rust engine (rust-nativo.js): each file is a sample `x.mzML` and no mzML is written; without the engine the recipe is shown
async function rawToMzml(/** @type {FileCarica[]} */ files,/** @type {unknown} */ box){const rb=window.MZLAB_RUST_READY?await window.MZLAB_RUST_READY:null;if(!rb||rb.disabled||!rb.nativo||!files.some(f=>/\.raw$/i.test(f.name)))return files;
  // the same .raw again (same name, size and date, its copy and index still in the browser storage): its sample stays the one of the list, nothing is copied or read again, no second row
  const out=[];for(const f of files){const hit=/\.raw$/i.test(f.name)?await NATIVO.cached(rb,[{name:f.name,blob:f}],ST.files||[],async()=>({samples:[{id:1}]})).catch(()=>null):null;
    if(!hit){out.push(f);continue}NATIVO.cachedRows(hit)}
  return NATIVO.raws(out,(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name))}
// an mzML with MS-Numpress arrays is read as it is by the engine through the `aperti` module (nativo.js numpress): no mzML is written, «Download .mzML» writes it on request
async function zipToFiles(/** @type {FileCarica[]} */ files,/** @type {CaricaRep} */ rep){if(!files.some(f=>/\.zip$/i.test(f.name)||f.mzlabZipError))return files;await loadScript("m:zip-open.js");return window.ZIPOPEN.expand(files,rep)}      // a .zip: its mass-spectrometry files take its place (zip-open.js)
// a .mzML.gz on the site: a stand-in File that the worker of the engine inflates into OPFS piece by piece (gz-flusso.js); a numpress one, or one without the stream, goes to the module (in memory, with a notice for a big file); a .mzXML.gz or .mea.gz is read as the plain file once inflated (G.native), without the stream it cannot be read here
async function gzToEngine(/** @type {FileCarica[]} */ files,/** @type {CaricaRep} */ rep){if(!files.some(f=>/\.gz$/i.test(f.name)))return files;await loadScript("m:gz-flusso.js");const G=window.GZFLUSSO,st=G.stream(),out=[],rb=await NATIVO.engine(),taken=[...(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name),...files.map(f=>f.name)];
  for(const f of files){if(!G.isGz(f.name)||f.mzlabNat||f.mzlabModulo){out.push(f);continue}
    if(/\.(mzxml|mea)\.gz$/i.test(f.name)){if(st){if(rb&&await NATIVO.cachedOne(rb,[{name:f.name,blob:f}],ST.files||[]))continue;const nm=/** @type {any} */ (window.LETTORI_MOD).mzmlName(f.name.replace(/\.gz$/i,""),taken);taken.push(nm);out.push(CartCarica.setDir(G.native(f,nm),CartCarica.dir(f)))}else{const m=I18N.t("err.file.gzStream");(rep.errs[m]=rep.errs[m]||[]).push(f.name)}continue}
    if(st&&!(await G.numpress(f))){out.push(CartCarica.setDir(G.stand(f),CartCarica.dir(f)));continue}
    const n=G.memoryNote(f);if(n)rep.notes.push(n);out.push(f)}
  return out}
async function numpressToNat(/** @type {FileCarica[]} */ files){const rb=window.MZLAB_RUST_READY?await window.MZLAB_RUST_READY:null,M=window.LETTORI_MOD;if(!rb||rb.disabled||!rb.nativo||window.MZLAB_DESKTOP||!M)return files;return NATIVO.numpress(files,async(/** @type {FileCarica} */ f)=>(await M.variante(f))==="aperti")}
// the desktop app reads the formats of the readers modules natively (NATIVO.desktop): its Files are stubs, a module of the page would get no bytes; an mzML of the disk asks the native side, one of the page its first bytes
// the site does the same for the one-file formats the engine reads through a module without an mzML in between (SITE_NAT); a file the module refuses (an `.lcd` with only UV data) goes on to rule R, which tells why
const SITE_NAT=[".ms",".qgd",".lcd",".cdf",".nc",".mzpeak",".mzxml",".mzdata",".mzdata.xml",".mzmlb",".mz5",".mbi",".peg",".smp",".uep",".jpf",".jsp",".jdx",".jcamp",".itm",".ita",".itmx",".itax",".epos",".pos",".rhit",".mcd",".im",".sac",".datx",".icp",".op",".bin",".h5",".iarc",".spc",".gaml",".animl",".mea",".qmp",".ffc",".mzdb",".penx",".trift",".mgf",".ms1",".ms2",".dta",".pkl",".xy",".txt",".run",".imzml",".gcd",".ch",".uv",".dx",".unt",".u2",".arw",".cmbx",".prm",".dat",".asc",".res",".result"];
async function moduliToNat(/** @type {FileCarica[]} */ files){const rb=window.MZLAB_RUST_READY?await window.MZLAB_RUST_READY:null,M=window.LETTORI_MOD,desk=!!window.MZLAB_DESKTOP;if(!rb||rb.disabled||!rb.nativo||!M||(!desk&&(LETT_FORCE||!rb.nativeSamples)))return files;
  const taken=[...(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name),...files.map(f=>f.name)],stub=(/** @type {FileCarica} */ f)=>/id=\d+/.test(f.type||"");
  return NATIVO.desktop(files,desk?M.extensions():SITE_NAT,async(/** @type {FileCarica} */ f)=>desk&&stub(f)||["misc",desk?"aperti":"misc"].includes(await M.variante(f)),async(/** @type {{ name: string, blob: Blob }[]} */ m)=>!desk&&await NATIVO.optical(m[0])?{samples:[]}:rb.nativeSamples(m),(/** @type {string} */ n)=>{const nm=M.mzmlName(n.replace(/\.gz$/i,""),taken);taken.push(nm);return nm},async(/** @type {{ name: string, blob: Blob }[]} */ m)=>NATIVO.cachedOne(rb,m,ST.files||[],()=>rb.nativeSamples(m)))}
// stem (lower case) -> {stem,wiff,scan}: a file of a SCIEX pair that came without the other, kept for a later loading
const WIFF_WAIT=new Map();
// SCIEX .wiff + .wiff.scan, paired by name (also when they come in different loadings): the Rust engine reads them as they are and each sample (injection) is a file of the list. Gives the files to go on with and the notices [message, name]
async function wiffToMzml(/** @type {FileCarica[]} */ files,/** @type {unknown} */ box,/** @type {AbortSignal} */ signal){const rb=window.MZLAB_RUST_READY?await window.MZLAB_RUST_READY:null,res=/** @type {any} */ ({files,errs:[]}),isW=(/** @type {FileCarica} */ f)=>/\.wiff(\.scan)?$/i.test(f.name);
  // the engine exists but cannot convert now (it stopped twice in a minute, or the page and its scripts are of two versions): say so, not «cannot be opened in the browser»
  if((rb?(rb.disabled||!rb.nativeSamples):window.MZLAB_RUST_ERR&&!window.MZLAB_PHONE)&&files.some(isW)){
    res.files=files.filter(f=>!isW(f));files.filter(isW).forEach(f=>res.errs.push([I18N.t(rb?"err.file.wiffEngine":"err.file.wiffLoad"),f.name]));return res}
  if(!rb||rb.disabled||!rb.nativeSamples||!files.some(isW))return res;
  res.files=files.filter(f=>!isW(f));const T=/** @type {(k: string, p?: unknown) => string} */ ((k,p)=>I18N.t(k,p)),dropped=new Set();
  // two files of one name and kind in one loading (loose files of two folders): no folder tells which .wiff goes with which .wiff.scan, so neither pair is opened
  const kinds=new Set(),twins=new Set();
  for(const f of files.filter(isW)){const sc=/\.scan$/i.test(f.name),stem=f.name.replace(/\.wiff(\.scan)?$/i,""),k=CartCarica.pairKey(f,stem),e=WIFF_WAIT.get(k)||{stem};if(kinds.has(k+sc))twins.add(k);kinds.add(k+sc);e[sc?"scan":"wiff"]=f;e.shown=false;if(!sc)e.stem=stem;WIFF_WAIT.set(k,e);dropped.add(k)}
  for(const k of twins){const e=WIFF_WAIT.get(k);WIFF_WAIT.delete(k);dropped.delete(k);res.errs.push([T("load.wiffTwin"),e.stem+".wiff"])}
  const taken=[...res.files.map((/** @type {FileRiga} */ x)=>x.name),...(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name)],pairs=/** @type {any[]} */ ([]),M0=window.LETTORI_MOD,probeOf=(/** @type {any} */ e)=>e.probe||(e.probe=M0&&window.LETTORI_FAM.sciex.sonda?M0.probe("sciex",members(e)).catch(()=>null):Promise.resolve(null));      // probeOf: the readers module's probe of a pair, asked once (dialog and opening)
  // a .wiff of the first programs holds its own spectra (wiff/embedded.rs): it is a dataset of one file and waits for no partner (`part`: the user opens it without, wiff-pair.js)
  for(const k of dropped){const e=WIFF_WAIT.get(k);if(e&&e.wiff&&!e.scan&&e.part)e.whole=true;else if(e&&e.wiff&&!e.scan&&rb.wiffWhole)try{e.whole=await rb.wiffWhole(e.wiff)}catch(_){}}
  const members=(/** @type {any} */ e)=>[e.wiff,...e.whole?[]:[e.scan]].map(f=>({name:f.name,blob:f}));
  // a pair is in the list as soon as its two files are together, before anything is read
  for(const [k,e] of [...WIFF_WAIT]){
    // a .wiff alone: after the loading it may turn out to be the method of an mzML (loneWiffs)
    if(!(e.wiff&&(e.scan||e.whole))){if(dropped.has(k)){if(e.wiff)(res.lone=res.lone||[]).push({e,rb});else res.errs.push([T("load.wiffWait"),e.scan.name])}continue}
    if(e.part&&!e.scan)WIFF_WAIT.set(k,{stem:e.stem,wiff:e.wiff,shown:true});else WIFF_WAIT.delete(k);e.row=e.stem+".wiff";pairs.push(e);CONVROWS.add(e.row,"open",memDesc(members(e).map(m=>m.blob)))}
  // a file with several samples: the user ticks which to open (wiff-choose.js; the engine lists them from the index; always asked, no setting); null = nothing to ask
  let pick=/** @type {any} */ (null);
  for(const e of pairs)e.nkey=NATIVO.key(e.stem);      // ONE key per dataset: the dialog's copies ahead and the opening land on the same stores
  const unpre=(/** @type {{ nkey: string }} */ e,end=true)=>pick&&pick.prefetch?Promise.resolve(rb.nativeUnprefetch(e.nkey,null,end)).catch(()=>{}):null;      // the dialog's copies of a pair no sample will use: holds go, unused stores are removed.
  // `end` false and awaited: the samples do open, without the copies of one sample each. The copy they share (the .wiff) stays: removed here, it went while the first sample was already opening from it
  if(pairs.length&&!(signal&&signal.aborted)){try{await loadScript("wiff-choose.js");pick=await WIFFCHOOSE.ask(pairs.map(e=>({key:e.row,name:e.wiff.name,nkey:e.nkey,mem:members(e),variant:()=>probeOf(e).then((/** @type {any} */ r)=>!!r&&r.reasons.includes("variant")),cached:(/** @type {unknown} */ j)=>NATIVO.cached(rb,members(e),ST.files||[],async()=>j).then((/** @type {unknown} */ h)=>!!h,()=>false)})),rb,{show:()=>pairs.forEach(e=>CONVROWS.set(e.row,"choose"))})}catch(x){pick=null;(res.notes=res.notes||[]).push(T("pick.failed",{reason:String(x&&/** @type {any} */ (x).message||x)}))}}
  for(const e of pairs)CONVROWS.set(e.row,"open");      // the dialog is gone: the neutral «Choose samples» ends and the clock of the opening starts
  // the name of each chosen sample of a file with several: the engine's column label (`sample_labels`, the one of `features --sample`), over every chosen sample of the loading at once so that
  // two samples of one name, in one file or two, are told apart by their file and number; without a choice (the dialog failed) the samples of the pair alone
  const LB=/** @type {Map<string, string>} */ (new Map());
  const labelSamples=async(/** @type {{ k: string, file: string, id: number, sample: string }[]} */ ms)=>{if(ms.length<2||!rb||!rb.nativeAsk)return;try{const r=await rb.nativeAsk({op:"natlabels",members:ms.map(m=>({file:m.file,id:m.id,sample:m.sample}))});r.labels.forEach((/** @type {{ label: string }} */ l,/** @type {number} */ i)=>LB.set(ms[i].k,l.label))}catch(_){}};
  const named=async(/** @type {any} */ e,/** @type {{ id: number, name?: string }[]} */ s,/** @type {number[] | null} */ want)=>{if(s.length>1&&!s.some(x=>LB.has(e.row+"#"+x.id)))await labelSamples(s.filter(x=>!want||want.includes(x.id)).map(x=>({k:e.row+"#"+x.id,file:e.wiff.name,id:x.id,sample:x.name||""})))};
  if(pick&&pick.picks)await labelSamples(pairs.flatMap(e=>{const ids=pick.picks.get(e.row),all=pick.names&&pick.names.get(e.row)||[];return ids&&all.length>1?all.filter((/** @type {{ id: number }} */ s)=>ids.includes(s.id)).map((/** @type {{ id: number, name: string }} */ s)=>({k:e.row+"#"+s.id,file:e.wiff.name,id:s.id,sample:s.name})):[]}));
  // each sample (injection) is a file of the list: the .wiff and the .wiff.scan are read as they are
  for(const e of pairs){
    if(signal&&signal.aborted){unpre(e);CONVROWS.finish(e.row,"cancel");continue}
    const want=/** @type {number[] | null} */ (pick&&pick.picks?pick.picks.get(e.row)||null:null),partial=!!want&&want.length<(pick.total.get(e.row)||0);
    if(pick&&(pick.cancelled||(want&&!want.length))){unpre(e);CONVROWS.drop(e.row);continue}      // a deliberate cancel is no news: no notice
    // a cache hit comes before anything is read; else the module probes the pair first: a «variant» one (every TOF) is read through it (`mod`) and the engine never parses it (a whole parse held the worker 4 s)
    try{const mem=members(e);let sp=/** @type {Promise<{ samples: any[] }> | null} */ (null);const parsed=()=>sp||(sp=rb.nativeSamples(mem));
      // the Centroid box of the sample dialog (off unless ticked, remembered for the session): ticked samples are centroided by the engine (`centroidato`), the others kept as profile; the note says which, with the scan count
      const cenOn=!!(pick&&pick.centroid!=null?pick.centroid:/** @type {any} */ (window).MZLAB_WIFF_CENTROID);
      const cenOf=(/** @type {string} */ nm,/** @type {{ why?: string, scans?: number }} */ x)=>{const c=cenOn&&x.why!=="empty"&&x.why!=="refused";if(c)(res.notes=res.notes||[]).push(T("note.wiff.centroided",{name:nm,scans:x.scans||0}));return c};
      let hit=partial?null:await NATIVO.cached(rb,mem,ST.files||[],parsed);if(hit&&hit.some((/** @type {any} */ x)=>!!(x.mzlabNat&&x.mzlabNat.centroid)!==cenOn))hit=null;      // the copy in the list was made with the other choice: open it again
      if(hit){NATIVO.cachedRows(hit);unpre(e);CONVROWS.drop(e.row);continue}      // the same pair again: its samples are in the list with their index, nothing is copied or read again (the copies the dialog made ahead go)
      const pr=await probeOf(e);      // an engine error counts only when the module does not take the pair
      if(pr&&pr.reasons.includes("variant")){const cs=pr.samples.length?pr.samples:[{id:1}],said=(/** @type {number} */ id)=>pick&&pick.names&&(pick.names.get(e.row)||[]).find((/** @type {{ id: number }} */ s)=>s.id===id);await named(e,cs,want);await unpre(e,false);cs.forEach((/** @type {{ id: number, name?: string, size?: number }} */ x,/** @type {number} */ i)=>{if(want&&pr.samples.length&&!want.includes(x.id))return;const nm=wiffName(e.stem,i+1,cs.length>1,taken,x.name,cs.length>1?LB.get(e.row+"#"+x.id):null);taken.push(nm);res.files.push(pr.samples.length?NATIVO.sample(nm,e.nkey,mem,i,x.id,cenOf(nm,said(x.id)||x),x.size,"sciex"):M0.stand(nm,mem,i,"sciex",x.size,e.wiff.name))});CONVROWS.drop(e.row);continue}      // no sample listed: the module cannot open the pair, its conversion tells why
      const pj=await parsed(),s=pj.samples,key=e.nkey;
      // the .wiff.scan holds sections the .wiff index does not list (copied during the acquisition): ONE calm note for the pair, the sections are samples of the list
      if(pj.unindexed)(res.notes=res.notes||[]).push(e.wiff.name+": "+T("warn.wiff.unindexed",{n:pj.unindexed.recovered+pj.unindexed.skipped,recovered:pj.unindexed.recovered,skipped:pj.unindexed.skipped}));
      // × on the row of the pair while it was parsed: its samples are not made (they would open by themselves)
      if(OPENNOW.held(e.row)){unpre(e);CONVROWS.finish(e.row,"cancel");continue}
      // a subset chosen: the engine plans which byte ranges of the pair those samples need (the same plan as `mzlab-cli sample select --ranges`) and only they are copied to OPFS; the app reads in place
      let ranges=/** @type {Record<string, number[][]> | null} */ (null);let rangesTag="";
      // the dialog copied each ticked sample ahead by the plan of that ONE sample (wiff-choose.js, rust-prefetch.js): the opening asks the same plan (the dialog's, or its own) so the copy is found in place
      const own=/** @type {Map<number, { ranges: Record<string, number[][]>, tag: string, whole: boolean }>} */ (new Map()),dlgPlans=pick&&pick.plans&&pick.plans.get(e.row),fail=(/** @type {unknown} */ x2)=>(res.notes=res.notes||[]).push(T("pick.rangeFailed",{name:e.wiff.name,reason:String(x2&&/** @type {any} */ (x2).message||x2)}));
      if(want&&pick.apart.has(e.row)&&!window.MZLAB_DESKTOP){try{for(const id of want.filter(i=>!s.some((/** @type {{ id: number, why?: string }} */ x)=>x.id===i&&(x.why==="empty"||x.why==="refused"))))own.set(id,(dlgPlans&&dlgPlans.get(id))||await WIFFCHOOSE.plan(rb,mem,id));if([...own.values()].some(g=>g.whole))own.clear()}catch(x2){own.clear();fail(x2)}if(!own.size)await unpre(e,false)}      // a whole plan (a reader with no section positions) has nothing to copy apart: the pair is copied once, as before
      if(!own.size&&partial&&want&&!window.MZLAB_DESKTOP){try{const pl=await rb.nativePlan(mem,want.join(","));rangesTag=String(pl.tag||"");ranges=Object.fromEntries(pl.members.map((/** @type {{ name: string, ranges: number[][] }} */ m)=>[m.name,m.ranges]))}catch(x2){fail(x2)}}
      await named(e,s,want);
      s.forEach((/** @type {{ id: number, name?: string, size?: number, why?: string, scans?: number }} */ x,/** @type {number} */ i)=>{if(want&&!want.includes(x.id))return;const nm=wiffName(e.stem,i+1,s.length>1,taken,x.name,s.length>1?LB.get(e.row+"#"+x.id):null),f=NATIVO.sample(nm,key,mem,i,x.id,cenOf(nm,x),x.size);const og=x.why==="empty"||x.why==="refused"?undefined:own.get(x.id);if(og){f.mzlabNat.ranges=og.ranges;f.mzlabNat.tag=og.tag}else if(ranges){f.mzlabNat.ranges=ranges;f.mzlabNat.tag=rangesTag}taken.push(nm);if(x.why)WHY.set(nm,x.why);if(pr)f.mzlabNat.probed=pr;res.files.push(f)})}      // the module's answer for the pair holds for its samples (moduloWants)
    catch(x_){unpre(e);const x=/** @type {Lanciato} */(x_);const M=window.LETTORI_MOD,fam=M&&x.json?M.retriable(x.json.error||x.json.error_key):"";if(fam)res.files.push(M.stand(wiffName(e.stem,1,false,taken),members(e),0,fam,undefined,e.wiff.name));
      // the pair cannot be read: the error stays on its row, with «Details» and the trace
      else{const er=x.json?I18N.err(x.json):x;CONVROWS.finish(e.row,"fail",{msg:er.message,diag:DIAG.da(er,{name:(e.scan||e.wiff).name,size:e.wiff.size+(e.scan?e.scan.size:0)})});continue}}
    CONVROWS.drop(e.row)}
  return res}
// Rule R (docs/agenti/readers-module.md): the readers module (lettori-modulo.js) writes the mzML of what the engine does not read, into OPFS, and the mzML enters upload() as any other: a file with an extension of the
// module, a sample the engine refused with an error of variant (File with `mzlabModulo`, made by LETTORI_MOD.stand), an mzML with numpress arrays, a .wiff pair the module's probe says the engine cannot do, and, with ?lettori=modulo, a .D folder (proof of the path).
const LETT_FORCE=/[?&]lettori=modulo\b/.test(location.search);
/** the family whose module takes `f` ("" = none): a sample the engine refused, a file with an extension only a module reads, a .wiff pair the module says the engine cannot do (probe) */
async function moduloWants(/** @type {typeof LETTORI_MOD} */ M,/** @type {FileCarica} */ f){
  if(f.mzlabModulo)return f.mzlabModulo.fam;if(f.mzlabGz)return "";const n=f.name.toLowerCase();
  if(M.extensions().some((/** @type {string} */ e)=>n.endsWith(e)))return M.famigliaDi([n]);
  // an mzML with numpress arrays: the engine refuses it (err.file.numpress), the module writes it again with zlib
  if(n.endsWith(".mzml")&&!f.mzlabNat){const v=await M.variante(f);if(v)return v}
  const nat=f.mzlabNat;if(!nat||nat.members[0].gz)return "";if(nat.members.length===1&&/\.mzml$/i.test(nat.members[0].name))return "";const fam=M.famigliaDi(nat.members.map((/** @type {{ name: string }} */ m)=>m.name));if(!fam)return "";
  if(LETT_FORCE&&nat.members.some((/** @type {{ name: string }} */ m)=>/\.d\//i.test(m.name)))return fam;
  // a sample the engine reads is read by the engine, whatever was opened before. Only a pair of a .wiff has the module's answer (`probed`, once per pair: wiffToMzml), and a variant pair (`mod`) is read through the module with nothing to convert
  return !nat.mod&&nat.probed&&nat.probed.reasons.length>0?fam:""}
// onFile(file, group): called for every file of the batch as soon as it is ready (a file the module does not take at once, a converted one when its conversion ends), so upload0 can read the first sample while the next ones convert
async function moduloToMzml(/** @type {FileCarica[]} */ files,/** @type {unknown} */ box,/** @type {CaricaRep} */ rep,/** @type {((f: FileCarica, g: any) => void) | undefined} */ onFile,/** @type {AbortSignal | undefined} */ signal,alone=true){
  const M=window.LETTORI_MOD;if(!M||!files.length)return files;
  const jobs=new Map();for(const f of files){const fam=await moduloWants(M,f);if(fam)jobs.set(f,fam)}if(!jobs.size){if(onFile)files.forEach(f=>onFile(f,null));return files}
  const g=ConvUI.group(signal),out=/** @type {any} */ ([]),taken=[...(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name),...files.filter(f=>!jobs.has(f)).map(f=>f.name)];
  // every file of the batch has its row (Queued) from the start, so the count over the table is the count of the headline
  const names=new Map();for(const f of jobs.keys()){const lot=f.mzlabModulo||f.mzlabNat,nm=lot?f.name:M.mzmlName(f.name.replace(/\.gz$/i,""),taken);taken.push(nm);names.set(f,nm);CONVROWS.add(nm,"wait")}
  let i=0;const given=new Set();
  for(const f of files){
    if(!jobs.has(f)){out.push(f);if(onFile)onFile(f,g);continue}
    i++;const lot=f.mzlabModulo||f.mzlabNat,nm=names.get(f);const mem=lot?lot.members:NATIVO.members(f);
    if(g.signal.aborted||OPENNOW.held(nm)||(!lot&&NATIVO.cachedModulo(mem,ST.files||[])))continue;
    let ready=null;CONVROWS.set(nm,"open");const ui=g.start(i,nm),dest=`${Date.now().toString(36)}-${Math.random().toString(36).slice(2,8)}.mzML`;
    try{const blob=await M.toMzml(jobs.get(f),mem,lot?lot.c:0,dest,(/** @type {{ scans: number, scansTotal: number, opened?: number }} */ p)=>{ui.update(p);if(p.opened!=null)CONVROWS.set(nm,"open",p.opened);else CONVROWS.set(nm,"run",p.scansTotal?Math.floor(100*p.scans/p.scansTotal):0)},ui.signal);
      ui.done();CONV.add(nm,blob,{fam:jobs.get(f),mem,c:lot?lot.c:0});M.note(nm,blob);ready=CartCarica.setDir(new File([blob],nm),FOLDERS.of(f));out.push(ready)}
    catch(e_){const e=/** @type {Lanciato} */(e_);ui.done();if(!e.cancelled){const x=e.json?I18N.err(e.json):e,m=x.message,who=f.mzlabModulo?.shown||f.name;if(!alone&&/\.txt$/i.test(who)&&x.key==="err.file.textNotSpectrum")continue;(rep.errs[m]=rep.errs[m]||[]).push(who);if(!(rep.diag||(rep.diag={}))[m])rep.diag[m]=DIAG.da(Object.assign(x,{fase:x.fase||"decode"}),{name:who,size:NATIVO.size(f)},await DIAG.leggiTesta(f.mzlabNat||f.mzlabModulo?new Blob([]):f))}}
    finally{CONVROWS.drop(nm)}
    if(ready){given.add(nm);if(onFile)onFile(ready,g)}}
  // only the rows of files never handed on: a handed one has its own row again (onFile), with its count of missing spectra
  for(const nm of names.values())if(!given.has(nm))CONVROWS.drop(nm);
  out.panel=g;return out}
function reportLoad(/** @type {CaricaRep} */ rep){
  const u=$("#unopen"),L=/** @type {string[]} */ ([]),T=/** @type {(k: string, p?: unknown) => string} */ ((k,p)=>I18N.t(k,p));let conv=/** @type {string[]} */ ([]);
  if(rep.unopen.length){
    // a known vendor format, one line per format: «SCIEX .wiff2 — recognised, not supported yet»
    const by=/** @type {Record<string, { x: { label: string, st: string }, n: number }>} */ ({}),names=rep.unopen.map(x=>x.name);
    rep.unopen.forEach(x=>{(by[x.label+x.st]=by[x.label+x.st]||{x,n:0}).n++;conv.push(x.ext)});
    for(const {x,n} of Object.values(by))L.push(`<p><b>${T(x.st==="read"?(n===1?"unopen.known.conv.one":"unopen.known.conv"):(n===1?"unopen.known.no.one":"unopen.known.no"),{n,label:esc(x.label)})}</b></p>`);
    L.push(`<details class="unopen-names"><summary>${T("unopen.names")}</summary><ul>${names.slice(0,5).map(x=>`<li>${esc(x)}</li>`).join("")}${names.length>5?`<li class="muted">${T("unopen.more",{n:names.length-5})}</li>`:""}</ul></details>`)}
  if(rep.other.length)L.push(`<p>${T("unopen.other",{n:rep.other.length,names:namesCut(rep.other,3)})}</p>`);
  const DG=/** @type {unknown[]} */ ([]), failures=/** @type {{msg:string,names:string[],why:string}[]} */ ([]);
  if(rep.quota&&rep.quota.left.length)L.push(QUOTALOTTO.nota(rep,esc));
  for(const [msg,names] of Object.entries(rep.errs)){const d=(rep.diag||{})[msg],why=d&&d.causa!=="unknown"&&d.codice!=="error.memoryBudget"?` ${I18N.t(`diag.cause.${d.causa}`)}`:"";if(d)DG.push(d);
    failures.push({msg,names,why});L.push(`<div class="fail"><p></p>${d?DIAG.html(d,esc,T):""}</div>`)}if(rep.unopen.some(x=>/\.wiff2$/i.test(x.name))||T("err.file.wiffNeeds2") in rep.errs)L.push((window.FORMATI_NOTI?.wiff2How(T,navigator.platform==="MacIntel"&&navigator.maxTouchPoints>1?"iPad":navigator.platform||""))||"");
  if(rep.methods.length)L.push(`<p>${T("load.note.method",{name:namesCut(rep.methods,3)})}</p>`);
  for(const n of rep.notes||[])L.push(`<p>${esc(n)}</p>`);
  if(rep.logs&&rep.logs.length)L.push(`<p class="muted">${T(rep.logs.length===1?"load.note.logs.one":"load.note.logs",{n:rep.logs.length,names:namesCut(rep.logs,3)})}</p>`);   // msconvert logs (*.wiff.log): known by-products, not data
  if(!L.length)return;
  const needHelp=rep.unopen.length||rep.other.length;
  u.innerHTML=L.join("")+`<div class="row">${needHelp?`<button type="button" class="sec" data-help="convert">${T("unopen.how")}</button>`:""}<button type="button" class="sec" data-a="close">${T("common.close")}</button></div>`;
  bindLoadFailures(u,failures);u.hidden=false;
  u.querySelector('[data-a=close]').onclick=closeUnopen;if(rep.quota)QUOTALOTTO.wire(u);
  u.querySelectorAll(".diag").forEach((/** @type {HTMLElement} */ el,/** @type {number} */ i)=>DIAG.cabla(el,DG[i],window.MZLAB_VERSION,T));}
document.addEventListener("keydown",e=>{if(e.key==="Escape"&&!e.defaultPrevented&&!window.CLOSABLE?.top()&&!$("#unopen").hidden&&$("#unopen").contains(document.activeElement)){e.preventDefault();closeUnopen()}});   // one Esc, one surface: an open help box («How to convert») goes first
// a .wiff without its .scan is the method of the mzML files made from it (same SHA-1): else it waits for its .scan
async function loneWiffs(/** @type {{ lone?: { e: { stem: string, wiff: File }, rb: any }[] }} */ wr,/** @type {CaricaRep} */ rep){
  for(const {e,rb} of wr.lone||[]){try{const r=await rb.metodoWiff(e.wiff);if(r.matched.length){WIFF_WAIT.delete(CartCarica.pairKey(e.wiff,e.stem));rep.notes.push(I18N.t("load.note.wiffMethod",{name:e.wiff.name,n:r.matched.length,files:namesCut(r.matched.map((/** @type {{ name: string }} */ x)=>x.name),3)}));continue}
      if(r.needs2){const m=I18N.t("err.file.wiffNeeds2");(rep.errs[m]=rep.errs[m]||[]).push(e.wiff.name);continue}}catch(_){}
    const m=I18N.t("err.file.wiffNoScan",{name:e.wiff.name});(rep.errs[m]=rep.errs[m]||[]).push(e.wiff.name)}}
const INFLIGHT=new Set(),fkey=(/** @type {FileRiga} */ f)=>f.name+"|"+f.size;
// the same file (name and size) already in the list, or being read now, is not loaded again: a short notice and its row lights up for a moment
// the AbortControllers of the loadings under way: «Cancel» (rows of the list, overlay of «Load data») stops them all
const LOADS=new Set();
// «Cancel»: the files not started are not read, the engine stops the copies and the indexes running (lr_cancel), the module its conversions; the files already loaded stay
async function cancelLoads(){for(const c of LOADS)c.abort();if(CONVQ.on())CONVQ.stop();const rb=window.MZLAB_RUST,names=CONVROWS.running().map((/** @type {{ name: string }} */ r)=>r.name);if(rb&&rb.rpc&&names.length)try{await rb.rpc({op:"lr_cancel",names})}catch(_){}}
// downloads the example files in order: the bytes are the first 40 % of the bar of each row (Content-Length); a cancel stops the rows, an error drops them and says why
async function fetchDemo(/** @type {string[]} */ names,/** @type {AbortSignal} */ signal){const out=[];
  try{for(const n of names){CONVROWS.set(n,"get",0);const r=await fetch("static/esempi/"+n,{signal});if(!r.ok)throw new Error(n);const len=+(r.headers.get("content-length")||0),parts=[];let got=0;
      if(r.body&&r.body.getReader){const rd=r.body.getReader();for(;;){const {done,value}=await rd.read();if(done)break;parts.push(value);got+=value.length;CONVROWS.set(n,"get",len?Math.floor(40*Math.min(1,got/len)):0,undefined,{done:got,total:len})}}else parts.push(await r.blob());
      CONVROWS.set(n,"wait",40);CONVROWS.base(n,40);out.push(new File(parts,n))}}
  catch(e_){const e=/** @type {Lanciato} */(e_);if(signal.aborted)names.forEach(n=>CONVROWS.finish(n,"cancel"));else{names.forEach(n=>CONVROWS.drop(n));fail(I18N.t("load.demo.error",{message:e.message}))}return []}
  return out}
// the names of this drop that are in the list as «Waiting for engine» rows (waitRows); the batch drops the ones it does not keep (keep) or does not use under that name (upload)
const PRE=/** @type {string[]} */ ([]);
function waitRows(/** @type {string[]} */ names){const out=/** @type {string[]} */ ([]);
  for(const n of names){if(out.includes(n)||CONVROWS.find(n)||ST.files.some((/** @type {FileRiga} */ g)=>g.name===n)||INFLIGHT.has(n))continue;CONVROWS.add(n,"engine");out.push(n)}
  if(out.length)CONVROWS.ready();      // the polite count region (#cvlive) is there from the first row
  return out}
// `demo`: names of example files still to download (static/esempi): their rows are in the list at once, in order, and the download is the first part of each row
/** @param {FileCarica[]} files @param {string} into @param {string[]} [demo] */
async function upload(files,into,demo){let pre=/** @type {string[]} */ ([]);
  // before the engine is ready the files are in the side list at once, «Waiting for engine»; the normal path takes the same rows over (no row goes and comes back)
  if(typeof AVVIO!=="undefined"&&AVVIO.stato==="pending"){pre=waitRows(demo||files.map(f=>f.name));
    // a loading under way for the work area (hint of the empty list gone with the first row, no jump when the engine is ready)
    if(pre.length){UPBUSY++;syncWork()}
    const ok=await AVVIO.pronto(pre.length>0);if(pre.length)UPBUSY--;
    if(!ok){syncWork();pre.forEach(n=>AVVIO.stato==="failed"?CONVROWS.finish(n,"fail",{msg:AVVIO.errore||""}):CONVROWS.drop(n));return}
    pre.forEach(n=>CONVROWS.skip.has(n)||CONVROWS.set(n,"wait",null));
    if(CONVROWS.skip.size){if(demo)demo=demo.filter(n=>!CONVROWS.skip.delete(n));else files=files.filter(f=>!CONVROWS.skip.delete(f.name));if(!(demo||files).length){syncWork();return}}
    PRE.push(...pre)}
  else if(typeof AVVIO!=="undefined"&&!(await AVVIO.pronto()))return;
  // a row of the wait whose file entered under another name (converted) or not at all goes with the batch, also when the saved session brought every file back meanwhile
  const rowsOut=()=>pre.forEach(n=>{const i=PRE.indexOf(n);if(i>=0)PRE.splice(i,1);const r=CONVROWS.find(n);if(r&&r.state==="wait")CONVROWS.drop(n)});
  const box=$("#up");fail();await filesFreed();
  if(demo){if(demo.filter(n=>OPENNOW.regive(n)).length)renderFiles();demo=demo.filter(n=>!ST.files.some((/** @type {FileRiga} */ g)=>g.name===n)&&!INFLIGHT.has(n));if(!demo.length)return rowsOut();files=[];demo.forEach(n=>INFLIGHT.add(n))}else{files=await openFormats(files);regiven(files);files=await restoreCopies(files);files=dropDups(files,await givenRows(files));if(!files.length)return rowsOut();files.forEach(f=>INFLIGHT.add(fkey(f)))}
  OPENNOW.given(demo||files.map(f=>f.name));if(!UPBUSY)CONVROWS.clearDone();if(typeof S!=="undefined"&&S.adding)STATO.aggiunta(false,"upload");UPBUSY++;syncWork();let mine=files;const ctl=new AbortController();LOADS.add(ctl);CONVROWS.onCancel=cancelLoads;if(demo)demo.forEach(n=>{CONVROWS.add(n,"wait");CONVROWS.base(n,0)});
  // for the diagnosis of the loading
  try{navigator.storage.estimate().then(e=>{window.MZLAB_STIMA=`${Math.round((e.usage||0)/1e6)} of ${Math.round((e.quota||0)/1e6)} MB`}).catch(()=>{})}catch(_){}
  try{if(demo){files=await fetchDemo(demo,ctl.signal);if(!files.length&&!ctl.signal.aborted)return false;files.forEach(f=>INFLIGHT.add(fkey(f)));mine=files}await upload0(files,into,box,ctl.signal);if(!demo&&into!=="dam"&&files.some(f=>/\.wiff(\.scan)?$/i.test(f.name)))loadScript("wiff-pair.js").then(()=>WIFFPAIR.offer(files)).catch(()=>{})}finally{
    rowsOut();FILETAB.flush();LOADS.delete(ctl);mine.forEach(f=>INFLIGHT.delete(fkey(f)));(demo||[]).forEach(n=>INFLIGHT.delete(n));UPBUSY--;syncWork();if(!UPBUSY){CONVROWS.onCancel=null;CONVROWS.skip.clear();CONVROWS.paint();cutNotice();IDLE.splice(0).forEach(ok=>ok());OPENNOW.note();window.ZIPOPEN&&window.ZIPOPEN.sweep()}}}
// a file the user gives with a sign the list cannot hold in its name enters with "_" (signFree, conversione.js) and the notice says so, once per .wiff pair; spaces at the ends go without a word
function signRename(/** @type {FileCarica[]} */ files,/** @type {CaricaRep} */ rep){const taken=[...(ST.files||[]).map((/** @type {FileRiga} */ x)=>x.name),...files.map(f=>f.name)];
  return files.map(f=>{const n=f instanceof File&&!f.mzlabNat&&!f.mzlabModulo?signFree(f.name,taken):null;if(!n)return f;taken.push(n);if(!/\.scan$/i.test(n)&&n!==f.name.trim())rep.notes.push(I18N.t("load.note.signRenamed",{from:f.name,to:n}));
    return CartCarica.renamed(f,n)})}
// A maker's file in the batch: a folder or a pair already grouped into one native sample keeps its mzML name, so its members say what it is
function makerFile(/** @type {FileCarica} */ f){const lot=/** @type {any} */ (f).mzlabNat||/** @type {any} */ (f).mzlabModulo;
  return (lot?lot.members.map((/** @type {{ name: string }} */ m)=>m.name):[f.name]).some((/** @type {string} */ n)=>!/\.(mzml|dam|exp|lcm)$/i.test(n))}
async function upload0(/** @type {FileCarica[]} */ files,/** @type {string | undefined} */ into,/** @type {unknown} */ box,/** @type {AbortSignal} */ signal){
  const rep=/** @type {CaricaRep} */ ({unopen:[],other:[],errs:{},methods:[],notes:[]}),rejected=/** @type {FileCarica[]} */ ([]);
  // by-products chosen on their own (not beside data files, not in a folder) are told as ignored: a choice with no answer looks broken
  const alone=files.every(f=>CartCarica.byproduct(f.name)&&!CartCarica.dir(f));
  files=await openFormats(await zipToFiles(files,rep));
  for(const f of files)if(f.mzlabFrom)rep.notes.push(I18N.t("load.note.openFormat",{from:f.mzlabFrom,to:f.name}));
  files=signRename(clashRename(files,rep),rep);
  if(files.some(f=>/\.(imzml|ibd|dx|run|ffc|dat)$/i.test(f.name))){await loadScript("m:imzml-pair.js");const p=window.IMZMLPAIR(files,CartCarica.pairKey);files=p.files;for(const n of p.alone){const m=I18N.t("err.file.imzmlPair",{name:n});(rep.errs[m]=rep.errs[m]||[]).push(n)}}
  if(files.some(makerFile))loadScript("m:new-file-watch.js").catch(()=>{});      // a maker's file: its version may be new
  // a batch bigger than the room the browser gives this site asks once, before copying (quota-lotto.js); not in the app, which reads the files where they are
  if(window.MZLAB_BROWSER&&!window.MZLAB_DESKTOP&&files.reduce((s,f)=>s+NATIVO.size(f),0)>=50<<20){if(files.some(makerFile))await loadScript("m:formati-noti.js");await loadScript("m:quota-lotto.js");files=await QUOTALOTTO.prima(files,rep,into);if(!files.length)return}
  const one=async (/** @type {FileCarica} */ f)=>{const isDam=isMethodFile(f.name);
    const cut=removedWhileLoading(f);if(cut||signal.aborted){if(!cut)CONVROWS.finish(f.name,"cancel");PROGRESSO.end(f.name);return}      // `cut`: the × of its row (upload-rows.js)
    const loadFailed=(/** @type {string} */ why)=>{LOADFAIL.add(f.name);LOADWHY.set(f.name,why);window.dispatchEvent(new CustomEvent("mzlab-load-failed",{detail:{name:f.name}}))};
    const pn=panel&&CONV.has(f.name)?panel:null,mono=()=>Math.floor(100*PROGRESSO.file(f.name));
    // the bar of the row (rowPc, progresso.js): a maker's file load 0-40, read 40-85, index 85-100; an mzML its stages weighed by their cost (mzmlFrac); the same fraction of the model always gives the same percent
    let lin=false;/* an example file has its download behind it (row floor, 40 %): the loading fills the rest of the bar, so it never waits at the floor and then jumps */const rp=()=>{const pc=rowPc(!!f.mzlabNat&&!lin,PROGRESSO.file(f.name)),fl=CONVROWS.find(f.name)?.floor||0;return Math.min(99,Math.floor(fl+(100-fl)*pc/100))},rowSt=(/** @type {string} */ phase)=>phase==="load"?"load":f.mzlabNat?NATIVO.rowState(phase):({read:"nscan",index:"idx"})[phase]||"index";
    LOADFAIL.delete(f.name);LOADWHY.delete(f.name);CONVROWS.set(f.name,f.mzlabNat?"index":"load",0);if(pn)pn.index(f.name,0);
    /** @param {{ done: number, total: number }} [det] */ const put=(/** @type {number} */ frac,/** @type {string} */ phase,/** @type {{ done: number, total: number } | null | undefined} */ sub,det)=>{PROGRESSO.set(f.name,frac,phase);const pc=rp();CONVROWS.set(f.name,rowSt(phase),pc,sub,det);if(pn)pn.index(f.name,Math.min(99,mono()))};
    // the worker tells the phase, the fraction, the scans of the sample done (done/total) or that the file waits for a free builder (wait); the last message goes to the diagnosis
    const onIdx=(/** @type {Event} */ e)=>{const d=/** @type {CustomEvent} */ (e).detail;if(d.name!==f.name)return;CONVROWS.note(f.name,`${d.phase||"?"} ${(+d.frac||0).toFixed(3)}${d.total?` scans ${d.done}/${d.total}`:""}${d.wait?" queued":""}${d.wait&&d.copies?` (copies at once ${d.copies})`:""}`);
      lin=!!d.linear;      // the app tells the scans decoded of the whole sample: the percent is that share as it is
      if(d.wait){CONVROWS.set(f.name,"wait",null);return}      // queued for a free builder: no percent, the bar keeps what is done
      if(d.phase==="load"){put(d.frac,"load",null,{done:d.done,total:d.total});return}
      put(d.frac,d.phase,d.total?{done:d.done,total:d.total}:null)};
    IDXTELL.set(f.name,onIdx);
    try{const j=await sendFile("api/upload?name="+encodeURIComponent(f.name),f,(/** @type {number} */ a,/** @type {number} */ b)=>{const pc=Math.min(99,mono());CONVROWS.set(f.name,"index",pc);if(pn)pn.index(f.name,pc)});
      if(j.error)throw I18N.err(j);if(removedWhileLoading(f))return await unload(f.name);FOLDERS.note(f);const x=(j.files||[]).find((/** @type {FileRiga} */ y)=>y.name===f.name);const rejectedEmpty=x?.kind==="empty"&&!WHY.has(f.name);    // A usable chromatogram may also have zero scans. Empty WIFF samples have their own explanation.
      if(rejectedEmpty){const m=I18N.t("files.drop.nothing");loadFailed(m);(rep.errs[m]=rep.errs[m]||[]).push(f.name);CONVROWS.drop(f.name)}
      else if(f.mzlabNat||x){if(x)clearLoadFailure(f.name);CONVROWS.finish(f.name,"done",{scans:x?x.n_spectra||x.scans||0:0,kind:x?(x.mixed||[]).length>1?"mixed":x.kind:"",missing:(/** @type {any} */ (window).MZLAB_LR?.missing?.get(f.name))||0,note:(/** @type {any} */ (window).MZLAB_LR?.noteKey?.(f.name))||""})}else CONVROWS.drop(f.name);
      if(pn)pn.index(f.name,100);mergeFiles(withLoaded(j.files),true);ST.methods=j.methods||ST.methods;renderMethods();if(isDam){rep.methods.push(f.name);if(typeof methodWarn==="function")methodWarn()}if(!isDam)OPENNOW.add(f.name);CONV.settle(f.name);if(!rejectedEmpty)rep.ok=(rep.ok||0)+1}
    catch(e_){const e=/** @type {Lanciato} */(e_);if(removedWhileLoading(f))return;if(e.key==="err.load.cancelled"){CONVROWS.finish(f.name,"cancel");return}loadFailed(e.message);
      // no room in the browser: no error of its own, it counts in the one message of the batch
      if(e.key==="error.quota"||e.key==="error.quotaWrite"){CONVROWS.drop(f.name);await loadScript("m:quota-lotto.js");QUOTALOTTO.refused(rep,f,into,e.key,e.message);return}
      if(e.key==="err.file.rawVersion")window.NEWFILE?.refused(e.params,NATIVO.size(f));      // a version nobody read: new-file-watch.js asks for it
      const d=DIAG.da(e,{name:f.name,size:NATIVO.size(f)},await DIAG.leggiTesta(f.mzlabNat||f.mzlabModulo?new Blob([]):f));
      // a sample of a maker's file: the error stays on its row, with «Details» and the trace of the loading
      if(CONVROWS.find(f.name)&&f.mzlabNat){CONVROWS.finish(f.name,"fail",{msg:e.message,diag:d});return}
      CONVROWS.drop(f.name);(rep.errs[e.message]=rep.errs[e.message]||[]).push(f.name);if(!(rep.diag||(rep.diag={}))[e.message])rep.diag[e.message]=d}finally{if(IDXTELL.get(f.name)===onIdx)IDXTELL.delete(f.name);PROGRESSO.end(f.name)}};
  // a saved fragmentation graph (g.json) opens by itself, without raw data: infusione-grafo-apri.js
  if(files.some(f=>/\.json$/i.test(f.name))){await loadScript("m:infusione-grafo-apri.js");files=await INFGAPRI.take(files,rep)}
  let panel=/** @type {{ index(name: string, pc: number): void, end(): void } | null} */ (null);
  const wr=await wiffToMzml(files,box,signal);files=await rawToMzml(wr.files,box);files=await numpressToNat(files);files=await moduliToNat(files);files=await gzToEngine(files,rep);for(const [m,n] of wr.errs)(rep.errs[m]=rep.errs[m]||[]).push(n);for(const n of wr.notes||[])rep.notes.push(n);
  // a file that is not for the list (a by-product, a format we do not read) is told in the notice; the others are kept
  const gone=(/** @type {string} */ n)=>{const i=PRE.indexOf(n);if(i>=0){PRE.splice(i,1);CONVROWS.drop(n)}};
  const keep=(/** @type {FileCarica} */ f)=>{if(CartCarica.byproduct(f.name)){gone(f.name);if(/\.log$/i.test(f.name))(rep.logs=rep.logs||[]).push(f.name);else if(alone)rep.other.push(f.name);return false}const k=fileKind(f.name);if(!k)return true;gone(f.name);rejected.push(f);if(k==="other")rep.other.push(f.name);else if(k.why){const m=I18N.t(k.why);(rep.errs[m]=rep.errs[m]||[]).push(f.name)}else if(k.why){const m=I18N.t(k.why,{name:f.name});(rep.errs[m]=rep.errs[m]||[]).push(f.name)}else rep.unopen.push({name:f.name,ext:k.ext,label:k.label,st:k.st});return false};
  // the same group dropped again: no second notice
  const dedupeNotice=()=>{if(rep.unopen.length){const h=groupHash(/** @type {FileCarica[]} */ (rep.unopen.map(x=>rejected.find(f=>f.name===x.name))));if(groupSeen(h)){rep.unopen=[];rep.other=[]}else groupMark(h)}};
  // a batch of up to 50 files is pipelined: each file is read as soon as it is ready (the first sample opens while the next ones convert); a bigger batch asks first (below) and goes as a whole
  const piped=files.filter(f=>!isMethodFile(f.name)).length<=50,runs=/** @type {Promise<void>[]} */ ([]);let chain=/** @type {Promise<void>} */ (Promise.resolve());
  if(piped&&files.some(makerFile))await loadScript("m:formati-noti.js");
  const early=piped?(/** @type {FileCarica} */ f,/** @type {any} */ g)=>{if(g)panel=g;if(!keep(f))return;PROGRESSO.begin(f.name,NATIVO.size(f));CONVROWS.add(f.name,"wait",f.mzlabNat?memDesc(f.mzlabNat.members.map(m=>({name:m.name,size:m.blob.size}))):"");CONVROWS.base(f.name,0);
    // browser: the engine's pool of workers queues the reads; desktop: one at a time
    if(window.MZLAB_BROWSER)runs.push(one(f));else chain=chain.then(()=>one(f))}:undefined;
  files=await moduloToMzml(files,box,rep,early,signal,alone);panel=/** @type {FileCarica[] & { panel?: typeof panel }} */ (files).panel||panel;
  if(piped){dedupeNotice();await Promise.all(runs);await chain;FILETAB.flush();await loneWiffs(wr,rep);if(panel)panel.end();reportLoad(rep);return}
  if(files.some(makerFile))await loadScript("m:formati-noti.js");
  files=files.filter(keep);
  dedupeNotice();
  // a folder of more than 50 data files asks once: «Choose» brings them in unticked
  const data=files.filter(f=>!isMethodFile(f.name));if(data.length>50&&!(await OPENNOW.many(data.length)))OPENNOW.hold(data.map(f=>f.name));
  // all the files of this loading are in the batch before the first one is read: the total only grows in precision, never goes back
  for(const f of files){PROGRESSO.begin(f.name,NATIVO.size(f));CONVROWS.add(f.name,"wait",f.mzlabNat?memDesc(f.mzlabNat.members.map(m=>({name:m.name,size:m.blob.size}))):"");CONVROWS.base(f.name,0)}
  // in the browser the engine builds the indexes of several files at once (pool of workers)
  if(window.MZLAB_BROWSER&&files.length>1)await Promise.all(files.map(one));else for(const f of files)await one(f);
  FILETAB.flush();await loneWiffs(wr,rep);if(panel)panel.end();reportLoad(rep)}
// a reloaded session: its files are already open, but the rows of the sample table (ST.files) are rebuilt from the engine's state, as for a first load;
// they take the roles, times and concentrations of the open files and ask no proposal from the names, which OPENNOW.sync would write over the saved ones
function restoreRows(/** @type {{ files?: FileRiga[], methods?: unknown[] }} */ d){mergeFiles(d.files||[],true);for(const f of ST.files)f.prop=1;pullOpen();
  // a file the notebook does not name was still loading when the page went away: it opens as on a first load (more than 50: a large folder, unticked as after «Choose»); one the student removed stays unticked
  const late=ST.files.filter((/** @type {FileRiga} */ f)=>f.kind in GORD&&!OPENNOW.isOpen(f.name)),coming=new Set(NB.ui?.coming),named=(/** @type {FileRiga} */ f)=>nbNamed.has(f.name)&&!coming.has(f.name);late.forEach((/** @type {FileRiga} */ f)=>{if(named(f))f.use=false;else if(coming.has(f.name))OPENNOW.add(f.name)});      // `coming`: the page went away while these were opening, however many
  const back=late.filter((/** @type {FileRiga} */ f)=>!coming.has(f.name)&&!named(f));if(back.length>50)back.forEach((/** @type {FileRiga} */ f)=>{f.use=false});else back.forEach((/** @type {FileRiga} */ f)=>OPENNOW.add(f.name));
  FILETAB.flush(true);ST.methods=d.methods||[];renderMethods();syncGroupBy();AWAY?.notice(true)}
function showStart(/** @type {{ files?: FileRiga[], methods?: unknown[] }} */ d){if(typeof AVVIO!=="undefined")AVVIO.rimuoviScheletro();mergeFiles(d.files||[]);ST.methods=d.methods||[];renderMethods();const aside=new Set(NB.ui?.aside);ST.files.forEach((/** @type {FileRiga} */ f)=>{if(aside.has(f.name))f.use=false;else OPENNOW.add(f.name)});applyView()}
$("#linkpick").onclick=()=>loadScript("m:public-link.js").then(()=>/** @type {any} */ (window).PUBLINK.show());$("#cartpick").onclick=()=>loadScript("cartella-puntata.js").then(()=>{if(CartPP.supported()||CartPP.S.native)CartPunt.choose();else $("#pickdir").click()});$("#pickdir").onchange=(/** @type {Event & { target: HTMLInputElement & { files: FileList } }} */ e)=>{CartCarica.fromInput(e.target.files);e.target.value=""};
// Chromium: the picker that gives file handles, so a .wiff / .wiff.scan alone can open the folder dialog in its own folder (wiff-pair.js); automated browsers and the others use the input
async function pickFiles(){const g=/** @type {any} */ (window);if(!g.showOpenFilePicker||!(g.MZLAB_FS_PICKER??!navigator.webdriver)){$("#pick").click();return}
  try{const hs=await g.showOpenFilePicker({multiple:true,id:"mzlab-data",types:[{description:I18N.t("load.pick.types"),accept:{"application/octet-stream":[".mzml",".mzxml",".raw",".wiff",".scan",".gz",".json",".zip"]}}]});
    const files=await Promise.all(hs.map((/** @type {any} */ h)=>h.getFile()));hs.forEach((/** @type {any} */ h)=>DROP.handles.set(h.name.toLowerCase(),h));upload(files,"data")}catch(x){if(!x||/** @type {{ name?: string }} */ (x).name!=="AbortError")$("#pick").click()}}
$("#drop").onclick=()=>pickFiles();$("#drop").onkeydown=(/** @type {KeyboardEvent} */ e)=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();$("#drop").click()}};$("#pick").onchange=(/** @type {Event & { target: HTMLInputElement & { files: FileList } }} */ e)=>{upload(withoutSequences([...e.target.files]),"data");e.target.value=""};
DROP.target($("#drop"),{over:()=>{}});
// Files dropped on the side panel of the data view open as any other (OPENNOW): a progress row each in the list (UPROWS), a note at the end of the batch
const DIRECT={tm:0};
const dropReady=()=>!!(S.sess&&!$("#v-data").hidden);
// a clean «added» is only announced and then fades away; warnings and failures stay 9 s
/** @param {unknown} [p] */ function directNote(/** @type {string} */ key,p){const n=$("#fl-note");clearTimeout(DIRECT.tm);n.textContent=key?I18N.t(key,p):"";n.hidden=!key;n.style.opacity="";
  if(key)DIRECT.tm=setTimeout(()=>directNote(""),9000)}
// The side list (the session and the landing before it) and the work area take a drop of files; the only visible sign is the page-wide overlay of drop-ovunque.js, the same over every part of the window
(()=>{const dz=$("#dfiles"),ws=$("#v-workspace"),ready=(/** @type {DragEvent} */ e)=>DROP.has(e)&&dropReady(),early=(/** @type {DragEvent} */ e)=>DROP.has(e)&&S.view==="data"&&!S.sess&&!S.opening;
  DROP.target(dz,{ready:(/** @type {DragEvent} */ e)=>ready(e)||early(e),over:(/** @type {boolean} */ v)=>{if(v&&S.sess)loadScript("groups-dnd.js")}});
  DROP.target(ws,{ready:(/** @type {DragEvent} */ e)=>DROP.has(e)&&!!S.sess&&S.view==="data"&&(ws.dataset.work==="panels"||ws.dataset.work==="add"),over:()=>{}});
  $("#addf").addEventListener("click",()=>directNote(""))})();
// with a world open the button switches to the other one (OPENNOW.toWorld); before, it picks the world to open
$("#hrmix-lr").onclick=()=>OPENNOW.toWorld(false);$("#hrmix-hr").onclick=()=>OPENNOW.toWorld(true);
// «Back» (and Esc) leave the landing reopened by «+» or left by closing every panel: the panels come back as they were, the scroll too; with no panel left the first file is shown
function backToWork(){if(!WORKBACK.on())return;const y=_addY;STATO.aggiunta(false,"back-to-work");
  workClosedAll(false);if(!E.panels.some((/** @type {Pannello} */ p)=>p.el)){const f=E.files.find((/** @type {FileAperto} */ g)=>!g.gone&&g.k===E.cur)||E.files.find((/** @type {FileAperto} */ g)=>!g.gone);if(f)soloFile(f)}
  applyView();if(y!=null)window.scrollTo(0,y)}
const WORKBACK={on:()=>!!(S.sess&&S.view==="data"&&!S.opening&&typeof E!=="undefined"&&E.files.some((/** @type {FileAperto} */ f)=>!f.gone)&&["add","landing"].includes($("#v-workspace").dataset.work||""))};
$("#backwork").onclick=backToWork;
document.addEventListener("keydown",e=>{if(e.key!=="Escape"||e.defaultPrevented||!WORKBACK.on())return;const a=document.activeElement;
  if(a&&a!==document.body&&/^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName))return;if(document.querySelector("dialog[open]:not([data-page]),#colpop,#fpop,#ctx:not([hidden])"))return;e.preventDefault();backToWork()});
// New session: QQRESET.ask (reset.js) asks once, then clears everything the app keeps in this browser and reloads
$("#newrun").onclick=()=>QQRESET.ask();
document.querySelectorAll("[data-ic]").forEach(e=>{e.innerHTML=QICON.get(e.dataset.ic,16);
  // the header icons sit next to their text label (the icon names are Italian)
  if(e.closest("header"))e.querySelectorAll("svg").forEach((/** @type {Element} */ v)=>{v.removeAttribute("aria-label");v.removeAttribute("role");v.setAttribute("aria-hidden","true")})});
// What is downloaded when (decided 8/10/2026, measured on the site): the engine (~10 MB compressed) at once, because Dati needs it;
// after it, one step per idle moment: OpenChemLib ~340 kB; Ketcher is warmed by first-paint.js (one policy: low priority, once loaded and no file loading,
// not with data saving on) or at once when the mouse goes on «Disegno»; the example files (~28 MB) only with their button.
/** @param {string} [as] */ function prefetch(/** @type {string[]} */ urls,as){urls.forEach(u=>{const l=document.createElement("link");l.rel=as==="module"?"modulepreload":"prefetch";l.href=u;if(as&&as!=="module")l.as=as;document.head.appendChild(l)})}
/** Light mode (leggera.js): nothing is fetched ahead */ const LIGHT=()=>!!(/** @type {any} */ (window).LEGGERA&&/** @type {any} */ (window).LEGGERA.on());
function prefetchIdle(){const idle=/** @type {any} */ (window).requestIdleCallback;
  const c=/** @type {any} */ (navigator).connection||{};if(c.saveData||LIGHT())return;
  // one step per idle moment, in this order: Disegno (OpenChemLib) (the Dati scripts are all in carica.js's list; the other language is fetched only when chosen)
  const steps=[()=>prefetch(["static/vendor/openchemlib.js"],"module")];
  const next=()=>{const f=steps.shift();if(!f||LIGHT())return;f();idle?idle(next,{timeout:8000}):setTimeout(next,2000)};
  idle?idle(next,{timeout:8000}):setTimeout(next,2000)}
{const b=document.querySelector('#nav button[data-v="draw"]');if(b){const warm=()=>{const w=/** @type {any} */ (window).MZLAB_WARM_KETCHER;if(w)w()};b.addEventListener("pointerenter",warm,{once:true});b.addEventListener("focus",warm,{once:true})}}
// draw.js (Disegno, with OpenChemLib) is not even fetched on a phone
{const s=document.createElement("script");s.type="module";s.src="static/draw.js";document.body.appendChild(s);init()}
