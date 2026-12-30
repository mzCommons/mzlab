"""Sample edits must identify one file before changing any roles."""
import shutil
import subprocess
from pathlib import Path

import pytest

pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="requires Node")
WEB = Path(__file__).resolve().parents[1] / "mzlab" / "web"
SETUP = """
const assert = require("node:assert/strict");
const read = file => require("fs").readFileSync(file + ".js", "utf8");
const load = code => require("vm").runInThisContext(code);
const alert = {};
const element = () => ({style:{}, append(...x){ this.kids = x; }, appendChild(){}, setAttribute(){}, remove(){}});
global.document = {dispatchEvent(){}, getElementById: () => null, createElement: element, body: element()};
global.I18N = {t: (key, p) => p?.list || key};
global.window = {avvisoAuto: box => { alert.textContent = box.kids[0].textContent; }};
global.CustomEvent = class {};
global.E = {files: [], panels: []};
global.S = {ref: {k: "auto"}};
global.HIDDEN = {all: () => []};
global.ST = {files: []};
let writes = 0;
global.fetch = async () => { writes++; };
load(read("ordine"));
load(read("samples-doc"));
const samples = require("./samples.js");
"""


def run(code):
    subprocess.run(["node", "-e", SETUP + code], cwd=WEB, check=True)


def test_literal_first_and_atomic_on_ambiguity():
    run(r"""
    const open = names => E.files = names.map(file => ({file, type:"sample"}));
    const table = text => samples.importTsv("filename\tsample_type\n" + text);
    for (const pair of [["A.raw","A.mzML"], ["A.raw","a.raw"], [" A.raw","A.raw"], ["A.raw#1","A.raw#2"]]) {
      for (const names of [pair, [...pair].reverse()]) {
        open(names);
        assert.equal(table(names[0] + "\tblank").changed, 1);
        assert.deepEqual(E.files.map(f => f.type), ["blank","sample"]);
        open(["other.raw", ...names]);
        const before = writes;
        const result = table("other.raw\tblank\nA\tblank");
        assert.equal(result.changed, 0);
        for (const name of names) assert.ok(result.ambiguous.includes(name));
        assert.ok(E.files.every(f => f.type === "sample"));
        assert.equal(writes, before);
      }
    }
    open(["one.raw","two.mzML"]);
    assert.equal(table("one\tblank\ntwo.mzML\tqc").changed, 2);
    assert.deepEqual(E.files.map(f => f.role), ["blank","qc"]);
    open(["ok.raw","same.raw","same.raw"]);
    assert.equal(samples.apply([{file:"ok.raw",role:"blank"},{file:"same.raw",role:"qc"}]), 0);
    assert.match(alert.textContent, /same\.raw/);
    assert.ok(E.files.every(f => f.type === "sample"));
    """)


@pytest.mark.parametrize("mode", ["restore", "part", "back"])
def test_saved_roles_follow_content(mode):
    run(f'const mode = "{mode}";' + r"""
    load(read("samples")); load(read("file-index")); load(read("layout")); load(read("session-away").replaceAll("export function", "function"));
    const name = "injection.raw", a = "a".repeat(64), b = "b".repeat(64);
    function reopen(saved, hashes) {
      alert.textContent = "";
      const list = saved.map(([sha256,kind]) => ({file:name,kind,sha256}));
      const files = hashes.map(sha256 => ({file:name,type:"sample",sha256}));
      global.NB = {session:list, ui:{files:list.map(({file}) => ({file})),panels:[]}};
      E.files = mode === "back" ? [] : files;
      if (mode === "restore") samples.restore(list);
      else {
        SAVEDNAMES.load(E.files); part();
        if (mode === "back") { E.files = files; rename(); back(); }
      }
      return files.map(f => f.role);
    }
    assert.deepEqual(reopen([[a,"blank"]],[b]), [undefined]);
    // the page of a restored work names it in the notice of the missing files, which it waits with
    const named = () => mode === "restore" ? alert.textContent.includes(name) : away.files.length > 0 && away.files.every(f => SAVEDNAMES.shown(f.file) !== f.file);
    assert.ok(named());
    for (const [saved, current] of [[a,""],[undefined,b],[a,a]]) {
      assert.deepEqual(reopen([[saved,"blank"]],[current]), ["blank"]);
      assert.equal(alert.textContent,"");
    }
    const saved = [[a,"blank"],[b,"qc"]];
    assert.deepEqual(reopen(saved,[b,a]), ["qc","blank"]);
    assert.deepEqual(reopen(saved,[a,b]), ["blank","qc"]);
    assert.deepEqual(reopen(saved,["",""]), [undefined,undefined]);
    assert.ok(named());
    """)


def test_saved_names_follow_content():
    """Every part of the saved work that names a file goes to the content it was made on; a name taken by another content waits under a name no file can have."""
    run(r"""
    load(read("samples")); load(read("file-index"));
    const a = "a".repeat(64), b = "b".repeat(64), c = "c".repeat(64), X = "x.mzML", Y = "y.mzML";
    const book = (h1, h2) => ({
      session: [{file:X,sha256:h1,kind:"blank"},{file:Y,sha256:h2,kind:"qc"}], sampleEx: {[X]:{n:1},[Y]:{n:2}}, mappaPunti: {[X+"|"+Y+"|1"]:[{rt:1}]},
      ui: { fileIds:1, files:[{file:X,label:X,color:"#111111"},{file:Y,label:"why",color:"#222222"}], ref:{k:X}, rowOrder:[X,Y], hidden:[{k:Y}],
        panels:[{k:X,ks:[Y,X],bg:Y,note:X,ints:[{key:"m|0|1",k:0}],away:[{file:X,k:0,int:{}}]}] } });
    const files = [{file:X,sha256:a},{file:Y,sha256:b}];
    global.NB = book(a, b); SAVEDNAMES.load(files); assert.deepEqual(NB, book(a, b));
    global.NB = book(b, a); SAVEDNAMES.load(files);
    assert.deepEqual(NB.session.map(e => [e.file,e.kind]), [[Y,"blank"],[X,"qc"]]);
    assert.deepEqual(NB.ui.files, [{file:Y,label:X,color:"#111111"},{file:X,label:"why",color:"#222222"}]);
    assert.deepEqual(NB.sampleEx, {[Y]:{n:1},[X]:{n:2}});
    assert.deepEqual(Object.keys(NB.mappaPunti), [Y+"|"+X+"|1"]);
    const p = NB.ui.panels[0]; assert.deepEqual([p.k,p.ks,p.bg,p.note,p.away[0].file], [Y,[X,Y],X,X,Y]);
    assert.deepEqual([NB.ui.ref.k,NB.ui.rowOrder,NB.ui.hidden[0].k], [Y,[Y,X],X]);
    // replaced: it waits, the notice says the plain name, and a second load changes nothing
    global.NB = book(c, b); SAVEDNAMES.load(files);
    const waits = NB.ui.files[0].file; assert.ok(waits.startsWith(X + "?") && NB.ui.panels[0].k === waits && NB.ui.files[1].file === Y);
    const before = JSON.stringify(NB); SAVEDNAMES.load(files); assert.equal(JSON.stringify(NB), before);
    assert.equal(SAVEDNAMES.shown(Y), Y); assert.notEqual(SAVEDNAMES.shown(waits), waits);
    // its content comes back under another name
    SAVEDNAMES.load([...files,{file:"x_2.mzML",sha256:c}]); assert.equal(NB.ui.panels[0].k, "x_2.mzML"); assert.equal(NB.session[0].file, "x_2.mzML");
    // a work of 1.2 (no `fileIds`): a maker's file goes by its name and gives the work the hash of now, an mzML with another content still waits
    global.MZLAB_LR = {sourceOf: n => n === X ? "x.lcd" : ""}; global.NB = book(c, a); delete NB.ui.fileIds; NB.ui.panels[0].ints[0].source = c;
    SAVEDNAMES.load([{file:X,sha256:b},{file:Y,sha256:"d".repeat(64)}]);
    assert.deepEqual([NB.session[0].file,NB.session[0].sha256,NB.session[0].oldId,NB.ui.panels[0].k,NB.ui.panels[0].ints[0].source], [X,b,undefined,X,b]);
    assert.ok(NB.session[1].file.startsWith(Y + "?") && NB.session[1].oldId === 1); delete global.MZLAB_LR;
    // one hash missing: the name, as before
    global.NB = book(undefined, b); SAVEDNAMES.load(files); assert.equal(NB.ui.panels[0].k, X);
    // a role typed in the loading table before the file opened wins over the saved one
    global.ST = { files: [{name:X,ed:1},{name:Y}], unit:"mgl" }; global.CU = {mgl:["mg/L",1],ugl:["ug/L",1e-3]}; global.roundc = v => v;
    load(read("shell").match(/^const inTableUnit=.*$/m)[0]);
    E.files = files.map(f => ({...f,type:"sample"})); samples.restore([{file:X,sha256:a,kind:"blank"},{file:Y,sha256:b,kind:"std",concentration:3,concentration_unit:"ug/L"}]);
    assert.deepEqual(E.files.map(f => [f.role,f.conc]), [[undefined,undefined],["std",3]]);
    assert.deepEqual([ST.files[1].role,ST.files[1].conc,ST.files[1].ed], ["std",0.003,1]); global.ST = { files: [] };
    // the parts of a mixed file, and the file itself
    global.NB = { session:[{file:X+"#MS1",sha256:b,kind:"blank"}], ui:{files:[{file:X+"#MS1"}],hidden:[{k:X}]} };
    SAVEDNAMES.load([{file:"z.mzML#MS1",sha256:b},{file:X,sha256:a}]); assert.deepEqual([NB.ui.files[0].file,NB.ui.hidden[0].k], ["z.mzML#MS1","z.mzML"]);
    """)


def test_the_container_name_reaches_the_first_part_of_a_file():
    """The load table knows a file by its name, the session by its parts: a file open in two parts is no doubt and never stops the edits of the others."""
    run(r"""
    E.files = ["a.raw#MS1","a.raw#MRM","b.mzML"].map(file => ({file, type:"sample"}));
    assert.equal(samples.apply([{file:"a.raw",role:"blank"},{file:"b.mzML",role:"qc"}]), 2);
    assert.deepEqual(E.files.map(f => f.role), ["blank",undefined,"qc"]);
    assert.equal(alert.textContent, undefined);
    """)


def test_a_saved_role_finds_its_file_under_another_name():
    """Two files with one name open as x and x_2: reopened in the other order they swap names (samples/relink.rs has the same rule)."""
    run(r"""
    const a = "a".repeat(64), b = "b".repeat(64), c = "c".repeat(64), sent = [];
    global.fetch = async (url, o) => { sent.push(...JSON.parse(o.body).files); };
    const saved = () => [{file:"x.mzML",sha256:a,kind:"blank"},{file:"x_2.mzML",sha256:b,kind:"std",concentration:2,concentration_unit:"mg/L"}];
    const open = list => E.files = list.map(([file,sha256]) => ({file,sha256,type:"sample"}));
    const roles = () => E.files.map(f => f.role);
    open([["x.mzML",b],["x_2.mzML",a]]);
    assert.equal(samples.restore(saved()).size, 2);
    assert.deepEqual(E.files.map(f => [f.role,f.type,f.conc]), [["std","standard",2],["blank","blank",null]]);
    assert.deepEqual(sent.map(e => [e.file,e.type]), [["x.mzML","standard"],["x_2.mzML","blank"]]);
    assert.equal(alert.textContent, undefined);
    // a third file took the name: its role waits for the right content and the notice comes once
    const list = saved();
    open([["x.mzML",c],["x_2.mzML",b]]);
    assert.deepEqual([...samples.restore(list)], [list[1]]);
    assert.deepEqual(roles(), [undefined,"std"]);
    assert.equal(alert.textContent, "x.mzML");
    alert.textContent = "";
    E.files.push({file:"x_3.mzML",sha256:a,type:"sample"});
    assert.deepEqual([...samples.restore([list[0]])], [list[0]]);
    assert.deepEqual(roles(), [undefined,"std","blank"]);
    assert.equal(alert.textContent, "");
    // two copies of one content: the same name first; the parts of a file share its hash
    open([["y.mzML",a],["x.mzML",a]]); samples.restore(saved()); assert.deepEqual(roles(), [undefined,"blank"]);
    open([["x.mzML#MRM",a],["x.mzML#MS1",a]]);
    samples.restore([{file:"x.mzML#MS1",sha256:a,kind:"blank"}]); assert.deepEqual(roles(), [undefined,"blank"]);
    """)


def test_a_unit_that_is_not_known_never_becomes_mg_per_l():
    run(r"""
    const at = i => [E.files[i].conc ?? null, E.files[i].cunit ?? null];
    E.files = ["a.mzML","b.mzML","c.mzML","d.mzML"].map(file => ({file, type:"standard"}));
    Object.assign(E.files[1], {conc:7, cunit:"µg/L"});
    const r = samples.importTsv("filename\tconcentration\tconcentration_unit\na\t10\tng/mL\nb\t10\tnmol/g\nc\t10\t\nd\t\tnM\n");
    assert.deepEqual([at(0), at(1), at(2), at(3)], [[10,"µg/L"], [7,"µg/L"], [10,"mg/L"], [null,null]]);
    assert.deepEqual([...r.warnings], ["b.mzML: 10 nmol/g".replace(".mzML","")]);
    assert.deepEqual([...r.bare], ["mg/L"]);
    // a saved table: the units of the engine in the units of the menu, one that is not known as written
    const saved = u => { const x = SAMPLES_DOC.fields({kind:"std", concentration:10, concentration_unit:u}); return [x.conc, x.cunit]; };
    assert.deepEqual([saved("ngml"), saved("nM"), saved("µg/L"), saved(null)], [[10,"µg/L"], [10,"nM"], [10,"µg/L"], [10,null]]);
    samples.importState([{name:"a.mzML", role:"std", concentration:3, conc_unit:"nM"}]);
    assert.deepEqual(at(0), [3,"nM"]);
    assert.equal(SAMPLES_DOC.entry(E.files[0], 0).concentration_unit, "nM");
    """)


def test_document_replicates_distinguish_concentration_units():
    run(r"""
    const rows = ["mg/L", "µg/L", "mg/L", "µg/L", undefined].map((cunit, i) =>
      ({file:"std-" + i + ".mzML", role:"std", conc:1, cunit, cx:{series:"A"}}));
    const saved = SAMPLES_DOC.doc(rows).samples;
    assert.deepEqual(saved.map(s => s.replicate), [1, 1, 2, 2, 3]);
    assert.deepEqual(saved.map(s => s.concentration_unit), ["mg/L", "µg/L", "mg/L", "µg/L", "mg/L"]);
    const reopened = saved.map(s => ({file:s.file, ...SAMPLES_DOC.fields(s)}));
    assert.deepEqual(SAMPLES_DOC.session(reopened).map(s => s.replicate), [1, 1, 2, 2, 3]);
    """)


def test_unknown_time_unit_preserves_time_and_confirmation_during_import():
    run(r"""
    E.files = ["a", "b", "c", "d", "e"].map(file => ({file, type:"sample", time:17, tconf:false}));
    Object.assign(E.files[1], {time:0, tconf:true});
    const result = samples.importTsv("filename,time,time_unit,replicate\n" +
      "a,0,weeks,R1\nb,8,constructor,R2\nc,2,h,R3\nd,,min,R4\ne,0,,R5\n");
    assert.deepEqual(E.files.map(f => [f.time, f.tconf, f.rep]), [
      [17,false,"R1"], [0,true,"R2"], [120,true,"R3"], [null,true,"R4"], [0,true,"R5"]
    ]);
    assert.deepEqual([...result.warnings], ["a: weeks", "b: constructor"]);
    """)


def test_waiting_role_returns_under_a_reused_name_across_saves():
    """A missing file replaces a different one. Only the displaced file should still be waiting."""
    run(r"""
    load(read("samples")); load(read("file-index")); load(read("layout")); load(read("session-away").replaceAll("export function", "function"));
    const a = "a".repeat(64), b = "b".repeat(64), c = "c".repeat(64);
    const row = (file, sha256, kind) => ({file, sha256, kind});
    const names = rows => rows.map(({file}) => ({file}));
    const saved = [row("keep.mzML", c, "sample"), row("x.mzML", a, "blank"), row("y.mzML", b, "qc")];
    global.NB = {session:saved, ui:{fileIds:1, files:names(saved), panels:[]}};
    function reload(hash, extra = []) {
      E.files = [row("keep.mzML", c), row("x.mzML", hash), ...extra].map(f => ({...f, type:"sample"}));
      SAVEDNAMES.load(E.files); SAMPLES.restore(NB.session); part();
      NB = JSON.parse(JSON.stringify({session:SAMPLES_DOC.session(E.files),
        ui:{fileIds:1, files:names(E.files), panels:[], away:save()}}));
    }
    reload(a);
    assert.deepEqual(NB.ui.away.session.map(e => e.kind), ["qc"]);
    for (let i = 0; i < 2; i++) {
      reload(b);
      assert.equal(E.files[1].role, "qc");
      assert.deepEqual(NB.ui.away.session.map(e => [e.file, e.kind, e.sha256]), [["x.mzML?" + a.slice(0, 16), "blank", a]]);
    }
    reload(b, [row("returned.mzML", a)]);
    assert.deepEqual(E.files.map(f => f.role), ["sample", "qc", "blank"]);
    assert.equal(NB.ui.away, undefined);
    """)
