"""«What can this number be?» (mzlab/web/calc-qui.js): the argument of the field (a number, the result of a sum, a formula), the groups of candidates
(lists, adducts, differences between adducts, neutral losses) with the tolerances of high and low resolution, and the low-resolution table without ppm."""
import json
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"

PRELUDE = f"""const fs=require('fs');
global.window={{}};global.I18N={{lang:'en',t:(k,p)=>k+(p?JSON.stringify(p):'')}};global.EH=s=>String(s);global.fmtFormula=s=>s;global.fmtAdduct=s=>s;global.NOMI={{KEY:k=>k}};
// stand-in for the reader of the page (calcola.js asks the Rust read/1; its own cases are in crates/mzlab-core/src/textread/tests.rs): digits and signs are a calculation, the rest a formula
global.calcRead=async(t,ans)=>{{t=t.trim();if(!t)return {{kind:'none'}};const s=t.replace(/ans/gi,'('+ans+')').replace(/[x×]/gi,'*').replace(/,/g,'.');
  if(!/^[0-9.+\\-*\\/() ]+$/.test(s))return {{kind:'formula'}};try{{const v=Function('return '+s)();return isFinite(v)?{{kind:'expr',v}}:{{kind:'expr',err:''}}}}catch(_){{return {{kind:'expr',err:''}}}}}};
const P=require({str(WEB / 'perdite.js')!r});const LISTE=require({str(WEB / 'liste.js')!r});const CQ=require({str(WEB / 'calc-qui.js')!r});
const AH=new Function(fs.readFileSync({str(WEB / 'calc-addotti-html.js')!r},'utf8')+';return CALCADDHTML')();
const E=new Function(fs.readFileSync({str(WEB / 'elements.js')!r},'utf8')+';return ELEMENTS')();
const EL=Object.fromEntries(E.map(e=>[e.s,e]));
const mono=s=>EL[s].iso.reduce((a,b)=>b[2]>a[2]?b:a)[1];
const mass=f=>{{let m=0;for(const [,s,n] of f.matchAll(/([A-Z][a-z]?)(\\d*)/g))m+=mono(s)*(n?+n:1);return m}};
// the list of the test: one known contaminant (N-butylbenzenesulfonamide [M+H]+)
const idx=LISTE.buildIndex([{{id:'t',name:'test',builtin:true,items:[{{id:'nbbs',name:'N-butylbenzenesulfonamide',mz:214.0896,adduct:'[M+H]+',pol:1}}]}}],null);
// stand-in for api/adduct_table: the Na-H difference only, with the window the page asks for
const asked=[];
const table=async(f,obs,tol,delta)=>{{asked.push({{f,obs,tol,delta}});const ref=+obs||400,win=+tol*1e-6*ref,d=+delta,hits=[];
  if(d&&Math.abs(21.98194-d)<=win)hits.push({{a:'[M+Na]+',b:'[M+H]+',d:21.98194,err_mda:(21.98194-d)*1000}});
  return {{formula:f||null,neutral:null,tol:+tol,rows:[],best:null,diffs:[{{pair:'Na',a:'[M+Na]+',b:'[M+H]+',pol:1,d:21.98194}}],delta:delta?{{value:d,hits}}:undefined}}}};
const dep={{idx,find:LISTE.find,findNominal:LISTE.findNominal,table,mass,losses:P.LOSSES,lossCombos:P.lossCombos}};
const HR={{hr:true,unit:'ppm',pol:1,tol:5,dec:4}},LR={{hr:false,unit:'da',pol:1,tol:0.5,dec:1}};
"""


def run(code):
    js = PRELUDE + "(async()=>{" + code + "})()"
    out = subprocess.run(["node", "-e", js], check=True, capture_output=True, encoding="utf-8").stdout
    return json.loads(out)


def test_the_argument_is_the_number_the_result_or_the_formula():
    r = run("console.log(JSON.stringify([await CQ.read('214',0),await CQ.read('100+114',0),await CQ.read('ans',214),await CQ.read('C9H10N2O',0),await CQ.read('',0),await CQ.read('1+',0)]))")
    assert [(a["kind"], a["v"] if a["kind"] == "num" else None) for a in r] == [("num", 214), ("num", 214), ("num", 214), ("formula", None), ("none", None), ("none", None)]


def test_214_in_low_resolution_finds_the_known_contaminant():
    r = run("const g=await CQ.groups(await CQ.read('214',0),LR,dep);console.log(JSON.stringify(g.filter(x=>x.id==='lists').map(x=>[x.n,x.items[0].name,x.items[0].diffDa])))")
    assert r[0][0] >= 1 and r[0][1] == "N-butylbenzenesulfonamide" and abs(r[0][2] + 0.0896) < 1e-3


def test_214_in_high_resolution_uses_ppm_not_nominal():
    r = run("const g=await CQ.groups(await CQ.read('214.0896',0),HR,dep);const l=g.find(x=>x.id==='lists');const g2=await CQ.groups(await CQ.read('214.2',0),HR,dep);console.log(JSON.stringify([l.n,Math.abs(l.items[0].err)<0.1,!!g2.find(x=>x.id==='lists')]))")
    assert r == [1, True, False]            # 214.2 is 0.11 Da away: a match in low resolution, none within 5 ppm


def test_30_in_low_resolution_explains_it_as_ch2o_and_other_losses():
    r = run("const g=await CQ.groups(await CQ.read('30',0),LR,dep);const p=g.find(x=>x.id==='losses');console.log(JSON.stringify(p.items.map(x=>x.ls.map(l=>l.f).join('+')+(x.kind==='rep'?'x'+x.n:''))))")
    assert "CH2O" in r and "H2O+H2O" not in r
    r = run("const g=await CQ.groups(await CQ.read('18',0),LR,dep);console.log(JSON.stringify(g.find(x=>x.id==='losses').items[0].ls[0].f))")
    assert r == "H2O"


def test_the_difference_21_98_is_na_minus_h_in_high_resolution():
    r = run("asked.length=0;const g=await CQ.groups(await CQ.read('21.98',0),HR,dep);const d=g.find(x=>x.id==='diff');console.log(JSON.stringify([d.items[0].a,d.items[0].b,asked.find(a=>a.delta).tol]))")
    assert r[:2] == ["[M+Na]+", "[M+H]+"] and float(r[2]) == pytest.approx(7.5)        # 0.003 Da at m/z 400: the narrowest window of a difference


def test_a_sum_is_the_argument_of_the_groups():
    r = run("const g=await CQ.groups(await CQ.read('15.9949+2.0157',0),HR,dep);console.log(JSON.stringify(g.map(x=>x.id)))")
    assert "losses" in r                     # 18.0106 = H2O


def test_low_resolution_gives_the_tolerance_in_da_to_the_adduct_engine():
    r = run("asked.length=0;await CQ.groups(await CQ.read('21.98',0),LR,dep);console.log(JSON.stringify(asked.find(a=>a.delta).tol))")
    assert float(r) == pytest.approx(1250)     # 0.5 Da at m/z 400


def test_no_match_drops_the_group():
    r = run("const g=await CQ.groups(await CQ.read('9999',0),LR,dep);console.log(JSON.stringify(g.map(x=>x.id)))")
    assert "lists" not in r and "losses" not in r


def test_the_adduct_table_has_ppm_in_high_resolution_only():
    tab = ("{formula:'C9H10N2O',neutral:176.0950,tol:5,best:0,diffs:[],rows:[{n:'[M+H]+',id:'mh',pol:1,common:true,k:1,z:1,shift:1.00728,mz4:177.1023,mz5:177.10226,mz1:177.1,nominal:177,ppm:1.2,m_if:null}]}")
    hr = run(f"console.log(JSON.stringify(AH.mainHtml({tab},true,true,{{pol:1,more:false}})))")
    lr = run(f"console.log(JSON.stringify(AH.mainHtml({tab},true,true,{{pol:1,more:false,lr:true,tolDa:0.5}})))")
    assert "calc.col.ppm" in hr and "177.1023" in hr and "calc.add.hit" in hr and "calc.add.hitDa" not in hr
    assert "calc.col.da" in lr and "calc.col.ppm" not in lr and "177.1023" not in lr and "177.1<" in lr and "calc.add.hitDa" in lr


def test_the_nearest_group_comes_first():
    r = run("const g=await CQ.groups(await CQ.read('18.0106',0),HR,dep);console.log(JSON.stringify(g[0].id))")
    assert r == "losses"


def test_the_resolution_comes_from_what_is_typed_when_no_file_is_open():
    r = run("const m=async t=>{const a=await CQ.read(t,0);return [CQ.mode(a).hr,CQ.mode(a).src,CQ.opts(a).tol]};console.log(JSON.stringify([await m('214'),await m('214.1'),await m('214.0896'),await m('214,0896'),await m('C9H10N2O'),await m('')]))")
    assert r == [[False, "short", 0.5], [False, "short", 0.5], [True, "decimals", 5], [True, "decimals", 5], [True, "formula", 5], [False, "none", 0.5]]


def test_the_open_files_decide_the_resolution_and_name_the_instrument():
    r = run("CQ.follow(()=>({hr:false,name:'QTRAP 3200'}),()=>1);const a=await CQ.read('214.0896',0);const lo=CQ.opts(a);CQ.follow(()=>({hr:true,name:'Orbitrap'}),()=>1);const hi=CQ.opts(await CQ.read('214',0));console.log(JSON.stringify([lo.hr,lo.mode,lo.tol,hi.hr,hi.mode.name,hi.tol]))")
    assert r == [False, {"hr": False, "src": "files", "name": "QTRAP 3200"}, 0.5, True, "Orbitrap", 5]


def test_there_is_no_resolution_switch_and_no_observed_value_in_the_choices():
    r = run("console.log(JSON.stringify([Object.keys(CQ.st),Object.keys(CQ.opts(await CQ.read('214',0)))]))")
    assert r[0] == ["ppm", "da", "pol", "unit"] and "obs" not in r[1] and "res" not in r[0]


def test_the_typed_number_is_the_observed_value_of_the_adduct_table():
    r = run("asked.length=0;await CQ.groups(await CQ.read('177.1023',0),HR,dep);console.log(JSON.stringify(asked.find(a=>!a.delta)))")
    assert float(r["obs"]) == pytest.approx(177.1023) and r["f"] == ""


def test_tolerance_unit_presets_follow_the_resolution_and_the_choice_is_remembered_per_mode():
    r = run("""const a=CQ.opts(await CQ.read('214',0)),b=CQ.opts(await CQ.read('214.0896',0));
      CQ.set({unit:{...CQ.st.unit,lr:'ppm'}});const c=CQ.opts(await CQ.read('214',0)),d=CQ.opts(await CQ.read('214.0896',0));
      CQ.set({unit:{...CQ.st.unit,hr:'da'}});const e=CQ.opts(await CQ.read('214.0896',0)),f=CQ.opts(await CQ.read('214',0));
      console.log(JSON.stringify([a,b,c,d,e,f].map(o=>[o.hr,o.unit,o.tol])))""")
    assert r == [[False, "da", 0.5], [True, "ppm", 5], [False, "ppm", 5], [True, "ppm", 5], [True, "da", 0.5], [False, "ppm", 5]]          # LR: 0.5 Da; HR: 5 ppm; each mode keeps its own unit


def test_the_same_unit_gives_the_same_results_in_both_modes():
    r = run("""const k=async o=>{const g=await CQ.groups(await CQ.read('214.0896',0),o,dep);return [g.map(x=>x.id+x.n).join(),asked.length&&asked[asked.length-1].tol]};
      const da={tol:0.5,unit:'da',pol:1},ppm={tol:5,unit:'ppm',pol:1};
      console.log(JSON.stringify([await k({...da,hr:true,dec:4}),await k({...da,hr:false,dec:1}),await k({...ppm,hr:true,dec:4}),await k({...ppm,hr:false,dec:1})]))""")
    assert r[0] == r[1] and r[2] == r[3]          # the unit decides, not the mode
    assert r[0][0] != r[2][0] or r[0][1] != r[2][1]          # and Da and ppm are not the same window
    # a window in Da reaches the engine as the equivalent ppm at the reference m/z of the differences (400): 0.5 Da = 1250 ppm
    assert abs(float(r[0][1]) - 0.5 / 400 * 1e6) < 1e-3 and float(r[2][1]) == 7.5          # 5 ppm at 400 is 0.002 Da: the window of a difference never gets under 0.003 Da (7.5 ppm)


def test_esi_plus_and_minus_toggle_on_their_own_and_one_always_stays_on():
    r = run("console.log(JSON.stringify([CQ.polToggle(1,-1),CQ.polToggle(0,1),CQ.polToggle(-1,-1),CQ.polToggle(0,-1),CQ.polToggle(1,1),"
            "CQ.polOk(0,1),CQ.polOk(0,-1),CQ.polOk(1,'+'),CQ.polOk(1,'-'),CQ.polOk(-1,'±'),CQ.polOk(-1,1)]))")
    assert r == [0, -1, 1, 1, -1, True, True, True, False, True, False]


def test_both_polarities_list_the_adducts_and_losses_of_both_signs():
    r = run("const one=p=>({...LR,pol:p});const f=async p=>(await CQ.groups(await CQ.read('30',0),one(p),dep)).find(g=>g.id==='losses');"
            "const n=async p=>{const g=await f(p);return g?g.items.length:0};console.log(JSON.stringify([await n(1),await n(-1),await n(0)]))")
    assert r[2] >= max(r[0], r[1])


def test_contaminant_lists_survive_a_failed_first_read():
    # the first read of api/contaminants fails (engine not up yet): the index must not stay empty for good; ready() reads again and the list answers
    r = run("""let n=0;const real=JSON.parse(fs.readFileSync(%r,'utf8'));
global.J=()=>++n===1?Promise.reject(new Error('engine lost')):Promise.resolve(real);
await LISTE.ready();const failed=LISTE.failed();
await LISTE.ready();
const g=await CQ.groups(await CQ.read('279',0),LR,{...dep,idx:LISTE.ensure()});
console.log(JSON.stringify([failed,LISTE.failed(),n,g.filter(x=>x.id==='lists').map(x=>x.n)]))""" % str(WEB / "contaminanti.json"))
    assert r == [True, False, 2, [4]]                         # four Keller ions at nominal 279 (the pesticide list is no longer a Contaminants source)


def test_contaminants_esi_negative_and_positive_lists_are_not_empty():
    # the shipped list has ions of both polarities; a number of the negative list is found with ESI- and not with ESI+
    r = run("""const real=JSON.parse(fs.readFileSync(%r,'utf8'));const ix=LISTE.buildIndex(real.lists,null);
const neg=ix.neg.find(x=>x.pol===-1&&x.mz>100);const d={...dep,idx:ix};
const f=async(v,pol)=>(await CQ.groups(await CQ.read(String(Math.round(v)),0),{...LR,pol},d)).filter(x=>x.id==='lists').map(x=>x.n);
console.log(JSON.stringify([ix.pos.length>0,ix.neg.length>0,(await f(neg.mz,-1))[0]>0]))""" % str(WEB / "contaminanti.json"))
    assert r == [True, True, True]


def test_docked_formula_does_not_wait_for_differences_or_overwrite_a_new_input():
    result = run(f"const ui = {str(WEB / 'calc-qui-ui.js')!r};" + """
    const input = {value:'c14h13f4n3o2s'}, sum = {innerHTML:''};
    const nodes = {'#calcin':input, '#calcsum':sum, '#calcout':{addEventListener(){}},
      '#calcdlg':{classList:{contains:()=>true}}};
    let release; const held = new Promise(resolve => release = resolve);
    const ask = async f => {
      if (!f || f==='c2') await held;
      return {formula:f.toUpperCase(),rows:[{pol:1}],diffs:[],best:null};
    };
    Object.assign(global,{CALCQUI:CQ,CALCQUIHTML:{},CALCADD:{table:ask},CALC:{ans:0},LISTE,
      document:{querySelector:s=>nodes[s]},LOSSES:P.LOSSES,lossCombos:P.lossCombos});
    E.files = [];
    window.setTimeout = setTimeout;
    require(ui);
    clearTimeout(CQ.calc.timer);
    const first = CQ.render(CQ.calc);
    await new Promise(resolve => setImmediate(resolve));
    const early = sum.innerHTML;
    input.value='c2';
    const old = CQ.render(CQ.calc);
    input.value='co';
    const latest = CQ.render(CQ.calc);
    release();
    await Promise.all([first, old, latest]);
    console.log(JSON.stringify([early,sum.innerHTML]));
    """)
    assert "C14H13F4N3O2S" in result[0]
    assert "CO" in result[1] and "C2" not in result[1]
