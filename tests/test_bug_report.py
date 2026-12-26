"""The text of the «Report a bug» and «Suggest an improvement» groups of the settings (mzlab/web/bug-report-testo.js, run by node): no file name, sample name or path in any field or in the JSON,
errors cut to one line with their stack frames reduced to site scripts, the link of the new issue (form bug.yml / suggestion.yml, label, at most 6000 characters)."""
import json
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
pytestmark = pytest.mark.skipif(not shutil.which("node"), reason="node missing")


def node(js: str):
    src = f"import * as B from {(ROOT / 'mzlab/web/bug-report-testo.js').as_uri()!r};globalThis.APP_NAME='mzLab';process.stdout.write(JSON.stringify({js}))"
    r = subprocess.run(["node", "--input-type=module", "-e", src], capture_output=True, text=True, encoding="utf-8", check=True)
    return json.loads(r.stdout)


def test_anonymize_strips_names_and_files():
    out = node("B.anonimizza('Cannot read Paziente_Rossi_t0.mzML and rossi_t0.raw\\nsecond line', ['Paziente_Rossi_t0.mzML','Campione Rossi'])")
    assert "Rossi" not in out and ".mzML" not in out and ".raw" not in out and "second" not in out and "<file>" in out
    assert node("B.anonimizza('x'.repeat(500), [], s=>s, 50).length") == 51


def test_anonymize_strips_folders_with_spaces():
    for p in ["/Users/jane/My Drive/project 1/a.raw", "/home/lab group/data set/a.mzML", "C:\\\\Users\\\\Jane Doe\\\\Lab Data\\\\a.wiff", "~/Lab Group/run 2/a.raw"]:
        out = node("B.anonimizza('Cannot read " + p.replace("'", "") + " now')")
        assert out == "Cannot read <folder>/<file> now", (p, out)
        for w in ("jane", "Jane", "My Drive", "project", "lab group", "Lab", "Group", "run 2"):
            assert w not in out, (p, out)


def test_file_summary_without_names():
    out = node("B.riassuntoFile([{file:'Segreto_Mario.mzML',size:2097152},{file:'altro.wiff.scan#2',size:512,format:'wiff'},{file:'x.mzML',size:3}])")
    assert out == "3 (mzML ×2, wiff ×1; total <10 MB)" and "Segreto" not in out
    assert node("B.riassuntoFile([])") == "0" and node("B.classeDimensione(2e9)") == ">1 GB"


SNAP = ("{version:'1.0.0',commit:'abc',date:'D',ua:'UA',mode:'web',view:'data (#/data)',lang:'en',screen:{sw:1920,sh:1080,iw:1500,ih:900,dpr:2},memory:8,cores:4,isolated:true,opfs:true,"
        "engine:'wasm ready, engine 1.0.0',tool:'spec',cards:'spec ×2',files:B.riassuntoFile([{file:'Paziente_Rossi_t0.mzML',size:5e6}]),settings:['theme'],sw:'active',storage:'5 settings entries',"
        "errors:[{where:'error',message:'Cannot read Paziente_Rossi_t0.mzML in /home/mrossi/dati/x.raw',stack:'Error: x\\n    at foo (https://h/mzlab/app.js?v=3&n=Rossi:12:5)\\n    at bar (https://h/Paziente_Rossi_t0.mzML:1:2)\\nbaz@https://h/a/b.js#frag:3:4'}],"
        "actions:['#load','#Rossi_t0-open','button[data-v=draw]']}")


def test_report_and_diagnostics():
    out = node(f"(()=>{{const d=B.campiDiagnostica({SNAP},['Paziente_Rossi_t0.mzML']);return B.rapporto({{what:'boom',diag:B.righe(d)}},k=>k)}})()")
    assert "## bug.r.what\n\nboom" in out and "## bug.r.diag" in out and "- mzLab: 1.0.0 (abc)" in out and "- Language: en" in out
    assert "- Screen and window: screen 1920x1080, window 1500x900, pixel ratio 2" in out and "- Device: 8 GB memory, 4 cores" in out and "- Cross-origin isolated: yes" in out
    assert "- Loaded files: 1 (mzML ×1; total <10 MB)" in out and "- Changed settings: theme" in out and "- Open cards: spec ×2" in out and "- Recent actions (oldest first):" in out
    assert "## bug.r.diag" not in node("B.rapporto({what:'a',diag:null},k=>k)")
    assert "bug.r.none" in node("B.rapporto({what:' ',diag:null},k=>k)")
    # no field when the page does not tell it (no deviceMemory, no OPFS answer)
    keys = node("B.campiDiagnostica({version:'1',date:'D',ua:'U',mode:'web',view:'v',lang:'en',files:'0',errors:[]}).map(f=>f.key)")
    assert "device" not in keys and "opfs" not in keys and "errors" in keys


def test_no_name_sample_or_path_in_any_field_or_json():
    names = "['Paziente_Rossi_t0.mzML','Campione Rossi']"
    res = node(f"(()=>{{const d=B.campiDiagnostica({SNAP},{names},s=>s.replace(/\\/home\\/[^\\s]*/g,'<path>'));return [B.righe(d).join('\\n'),JSON.stringify(d.map(f=>f.value)),B.rapporto({{what:'',diag:B.righe(d)}},k=>k)]}})()")
    for text in res:
        for bad in ("Rossi", "Paziente", "mrossi", "/home", ".mzML", ".raw", "Campione", "frag", "v=3", "n=Rossi"):
            assert bad not in text, (bad, text)
    assert "<file>" in res[0] and "foo app.js:12:5" in res[0] and "baz b.js:3:4" in res[0], res[0]
    # the same fields untick: an unticked key is gone from the text and the JSON
    out = node(f"(()=>{{const d=B.campiDiagnostica({SNAP},{names});const off=new Set(['errors','actions']);return [B.righe(d,off).join('\\n'),d.filter(f=>!off.has(f.key)).map(f=>f.key)]}})()")
    assert "Recent errors" not in out[0] and "Recent actions" not in out[0] and "errors" not in out[1] and "actions" not in out[1] and "version" in out[1]


def test_stack_frames_keep_only_site_scripts():
    fr = node("B.telai('Error: m\\n    at f (https://x.io/mzlab/app.js?a=1:7:8)\\n    at async g (blob:https://x.io/uuid:1:1)\\nh@https://x.io/dati/Rossi.raw:3:4\\n    at <anonymous>')")
    assert fr == ["f app.js:7:8", "g <file>:1:1", "h <file>:3:4"], fr
    assert len(node("B.telai(Array.from({length:30},(_, i)=>'at f (https://x.io/a.js:'+i+':1)').join('\\n'))")) == 8


def test_suggestion_has_minimal_fields_and_fixed_headings():
    keys = node(f"B.campiDiagnostica({SNAP},[],s=>s,B.TIPI.suggestion.keys).map(f=>f.key)")
    assert keys == ["version", "view", "lang"], keys
    out = node("B.rapporto({what:'idea',kind:'suggestion',diag:['- mzLab: 1']},k=>k)")
    assert out.split("\n")[0] == "## sug.r.what" and "sug.r.doing" not in out and "\n## bug.r.diag\n" in out
    assert node("B.titolo('', 'idea', B.TIPI.suggestion.prefix)") == "Suggestion: idea"


def test_issue_links_never_carry_report_data():
    for kind, template, label in [('bug', 'bug', 'bug'), ('suggestion', 'suggestion', 'suggestion'), ('crash', 'bug', 'bug')]:
        u = node("B.urlIssue({kind:'" + kind + "',title:'private',body:'à€😀'.repeat(3000),ambiente:'UA',cut:'CUT'})")
        assert u == {"url": f"https://github.com/mzCommons/mzlab/issues/new?template={template}.yml&labels={label}", "truncated": False}


def test_title():
    assert node("B.titolo('', 'vuoto')") == "[Bug] vuoto"
    assert node("B.titolo('linea uno\\nlinea due', 'v')") == "[Bug] linea uno"
    assert len(node("B.titolo('parola '.repeat(40), 'v')")) < 90


def test_lowercase_kebab_ids_and_function_names_built_from_a_name_are_hidden():
    names = "['Paziente Rossi_t0.mzML']"
    out = node(f"(()=>{{const d=B.campiDiagnostica({{actions:['#paziente-rossi-open','#rossi-t0','#load','button[data-v=draw]']}},{names});return d.find(f=>f.key==='actions').value}})()")
    assert out == ["<id>", "<id>", "#load", "button[data-v=draw]"], out
    fr = node(f"B.telai('at openPazienteRossi (https://x.io/mzlab/app.js:7:8)\\n    at paziente_rossi_t0 (https://x.io/mzlab/app.js:1:2)\\n    at f (https://x.io/mzlab/app.js:3:4)', 8, {names})")
    assert fr == ["<fn> app.js:7:8", "<fn> app.js:1:2", "f app.js:3:4"], fr


def test_crash_report_keys_and_link():
    """The error-box report holds only version, system, mode, engine and the recent errors (no view, files, settings, actions), and opens the bug form."""
    out = node("""(() => { const d = {version:'1.2', commit:'abc', ua:'UA', mode:'web', engine:'wasm', view:'data', files:[{file:'Secret_Anna.mzML',size:5}], settings:['x'],
      errors:[{where:'error', message:'Cannot read Secret_Anna.mzML', stack:'Error\\n at f (https://x/y/app.js:1:2)'}], actions:['#go']};
      const f = B.campiDiagnostica(d, ['Secret_Anna.mzML'], s => s, B.TIPI.crash.keys), body = B.rapporto({what:'', kind:'crash', diag:B.righe(f)}, k => k);
      const u = B.urlIssue({kind:'crash', title:B.titolo('', 'x', B.TIPI.crash.prefix), body, ambiente:'UA', cut:'cut'});
      return {keys: f.map(x => x.key), body, url: u.url}; })()""")
    assert out["keys"] == ["version", "ua", "mode", "engine", "errors"]
    assert "Secret" not in out["body"] and ".mzML" not in out["body"] and "Files" not in out["body"] and "Recent actions" not in out["body"]
    assert "template=bug.yml" in out["url"] and "labels=bug" in out["url"]


def test_diagnostics_are_grouped_and_short_lists_stay_flat():
    gr = node(f"B.groupFields(B.campiDiagnostica({SNAP})).map(g=>[g.id,g.fields.map(f=>f.key)])")
    assert [g[0] for g in gr] == ["app", "system", "engine", "state"]
    flat = [k for g in gr for k in g[1]]
    assert sorted(flat) == sorted(node(f"B.campiDiagnostica({SNAP}).map(f=>f.key)")) and len(flat) == len(set(flat)), "every field is in exactly one group"
    assert gr[0][1] == ["version", "date", "mode", "lang"] and "errors" in gr[3][1] and "actions" in gr[3][1]
    assert node(f"B.groupFields(B.campiDiagnostica({SNAP},[],s=>s,B.TIPI.suggestion.keys)).map(g=>g.id)") == [""]
    # a key no group knows goes to «other»; an empty group is dropped
    assert node("B.groupFields([{key:'x',label:'x',value:1,lines:[]},{key:'version',label:'v',value:1,lines:[]},{key:'y',label:'y',value:1,lines:[]},{key:'z',label:'z',value:1,lines:[]}]).map(g=>g.id)") == ["app", "other"]


def test_earlier_crashes_of_the_app_are_a_field_the_user_can_untick():
    note = "2026-01-02T03:04Z mzLab 9.9.9, windows x86_64, web view 1.0: the engine stopped at crates/mzlab-core/src/a.rs:1:2 (index out of bounds: the len is 3 but the index is 7), during 1 flow run"
    out = node("(()=>{const f=B.campiDiagnostica({version:'1',crashes:[" + repr(note) + "],errors:[]},['Secret_Anna.mzML'],s=>s,B.TIPI.crash.keys);"
               "return {on:B.righe(f),off:B.righe(f,new Set(['crashes'])),none:B.campiDiagnostica({version:'1',crashes:[]}).map(x=>x.key)}})()")
    assert "  - " + note in out["on"] and note not in "\n".join(out["off"]) and "crashes" not in out["none"]
