"""Confidence levels (mzlab/web/livelli.js + the data file livelli-1.js): synthetic cases for every level, the evidence lines, the chemist's decision
(2b is never assigned by the program), the thresholds (storage, workflow file) and the hidden «attributio» profile."""
import json
import re
import subprocess
from pathlib import Path

import pytest

WEB = Path(__file__).resolve().parent.parent / "mzlab" / "web"

PRE = f"""globalThis.window = globalThis; const store = {{}};
globalThis.localStorage = {{ getItem: k => (k in store ? store[k] : null), setItem: (k, v) => {{ store[k] = String(v); }} }};
globalThis.NOMI = require({str(WEB / 'nomi.js')!r}); require({str(WEB / 'livelli-1.js')!r}); const L = require({str(WEB / 'livelli.js')!r});
const c = (ent, shared, dprec, name = 'A', ik = 'AAAAAAAAAAAAAA-X', extra = {{}}) => ({{ ent, cos: ent - 0.05, shared, dprec, name, ik, lib: 'LIB', nlib: 30, ...extra }});
"""


def run(code):
    p = subprocess.run(["node", "-e", PRE + code], check=True, capture_output=True, encoding="utf-8")
    return json.loads(p.stdout)


def lv(code):
    return run(f"console.log(JSON.stringify((() => {{ {code} }})()))")


def test_data_file_is_versioned_and_has_two_profiles():
    d = run("console.log(JSON.stringify({f: L.data.format, p: Object.keys(L.data.profiles), vis: L.names(), def: L.profileName(), order: L.ORDER}))")
    assert d["f"] == "levels/1" and d["p"] == ["mzlab", "attributio", "lr"] and d["vis"] == ["mzlab"] and d["def"] == "mzlab"
    assert d["order"] == ["1", "2a", "2b", "3a", "3b", "4", "5", "0"]


def test_attributio_profile_carries_the_draft_values():
    t = run("console.log(JSON.stringify(L.thresholds('attributio')))")
    assert t["cosine_min"] == 0.70 and t["shared_ions_min"] == 4 and t["precursor_ppm_max"] == 15.0 and t["cosine_conflict_margin"] == 0.05
    assert run("console.log(JSON.stringify(L.data.profiles.attributio.cascade.map(x => x.basis)))")[:3] == ["reference standard", "spectral library", "diagnostic evidence"]


@pytest.mark.parametrize("code,level,why", [
    ("return L.assess({cands: [c(.9, 8, 2)], nScans: 3})", "2a", "2a"),                                           # every gate passes
    ("return L.assess({cands: [c(.9, 8, 2)], nScans: 1})", "2a", "2a"),                                           # one scan is enough: DDA excludes the ion after its MS2
    ("return L.assess({cands: [c(.9, 8, 2)], nScans: 0})", "3a", "confirm"),                                      # no scan counted
    ("return L.assess({cands: [c(.9, 8, 2)]})", "2a", "2a"),                                                      # the number of scans unknown counts as one, which is enough
    ("return L.assess({cands: [c(.90, 8, 2), c(.88, 8, 2, 'B', 'BBBBBBBBBBBBBB-X')], nScans: 3})", "3a", "confirm"),  # two close candidates of different structure
    (r"return L.assess({cands: [c(.90, 8, 2, 'acid'), c(.88, 8, 2, 'acid\u0345', 'BBBBBBBBBBBBBB-X')], nScans: 3})", "3a", "confirm"),
    ("return L.assess({cands: [c(.90, 8, 2), c(.89, 8, 2, 'A2', 'AAAAAAAAAAAAAA-Y')], nScans: 3})", "2a", "2a"),     # same first block: stereoisomers are not competitors
    ("return L.assess({cands: [c(.90, 8, 2), c(.70, 8, 2, 'B', 'BBBBBBBBBBBBBB-X')], nScans: 3})", "2a", "2a"),     # clear lead
    ("return L.assess({cands: [c(.65, 8, 2)], nScans: 5})", "3a", "provvisorio"),                                 # entropy between 0.60 and 0.75
    ("return L.assess({cands: [c(.90, 8, 8)], nScans: 5})", "3a", "provvisorio"),                                 # precursor 8 ppm away
    ("return L.assess({cands: [c(.90, 3, 2, 'A', 'AAAAAAAAAAAAAA-X', {nlib: 4})], nScans: 3})", "2a", "2a"),       # a library spectrum of 4 peaks needs only 3
    ("return L.assess({cands: [c(.90, 3, 2)], nScans: 3})", "3a", "provvisorio"),
    ("return L.assess({cands: [c(.50, 8, 2)], nScans: 3})", "5", "none"),                                        # nothing above the gates, no analog
    ("return L.assess({cands: [c(.50, 8, 2)], nScans: 3, formulaUnique: true})", "4", "formula"),
    ("return L.assess({cands: [], nScans: 3})", "5", "empty"),
    ("return L.assess({cands: [], analogs: [{name: 'An', mcos: .8, matched: 6, delta: 15.9949}]})", "3b", "analogo"),   # an analog only
    ("return L.assess({cands: [], analogs: [{name: 'An', mcos: .4, matched: 6, delta: 15.9949}]})", "5", "empty"),
])
def test_proposed_level(code, level, why):
    r = lv(code)
    assert (r["proposed"], r["why"]) == (level, why) and r["decided"] is None, r


def test_level_1_only_with_the_standard_marked_by_the_user():
    ok = lv("return L.assess({cands: [c(.9, 8, 2)], nScans: 3, std: {name: 'S', drt: 0.05, ent: .85, dprec: 2}})")
    assert ok["proposed"] == "1" and ok["why"] == "standard"
    for std in ("{name: 'S', drt: 0.30, ent: .85, dprec: 2}", "{name: 'S', drt: 0.05, ent: .70, dprec: 2}", "{name: 'S', drt: 0.05, ent: .85, dprec: 9}"):
        r = lv(f"return L.assess({{cands: [c(.9, 8, 2)], nScans: 3, std: {std}}})")
        assert r["proposed"] == "2a", (std, r["proposed"])                      # the standard fails a gate: the library decides
    assert lv("return L.assess({cands: [c(.99, 20, 0)], nScans: 9})")["proposed"] == "2a"       # a perfect library match is never 1


def test_the_program_never_proposes_2b():
    r = run("""const out = new Set(); for (const ent of [0, .5, .65, .8, .99]) for (const sh of [1, 3, 8]) for (const pp of [0, 3, 9]) for (const n of [1, 2, 5])
      for (const an of [null, [{name: 'x', mcos: .9, delta: 1}]]) for (const std of [null, {drt: 0, ent: 1, dprec: 0}]) out.add(L.assess({cands: [c(ent, sh, pp)], analogs: an, nScans: n, std}).proposed);
      console.log(JSON.stringify([...out]))""")
    assert "2b" not in r and set(r) <= {"1", "2a", "3a", "3b", "4", "5", "0"}


def test_evidence_has_one_line_per_gate_with_value_threshold_and_outcome():
    r = lv("return L.assess({cands: [c(.62, 8, 2)], nScans: 3})")
    assert len(r["gates"]) == 5 and len(r["lines"]) == 5
    assert "entropy 0.62 vs 0.75 ✗" in r["lines"], r["lines"]
    assert any(x.startswith("|Δ precursor| 2.0 vs 5.0 ppm ✓") for x in r["lines"]), r["lines"]
    assert r["decisive"].startswith("L3a: tentative")


def test_decisive_sentence_of_the_gates_that_pass_and_of_no_source():
    assert lv("return L.assess({cands: [c(.9, 8, 2)], nScans: 3})")["decisive"] == "L2a: the library LIB passes every gate (A)"
    assert lv("return L.assess({cands: [c(.5, 8, 2)], nScans: 3})")["decisive"].startswith("No source above the gates; the closest: A: entropy 0.50 vs 0.75 ✗")


def test_decision_of_the_chemist():
    r = lv("""const out = []; const r3 = L.assess({cands: [c(.9, 8, 2)], nScans: 0}), r5 = L.assess({cands: []}), r2a = L.assess({cands: [c(.9, 8, 2)], nScans: 3});
      out.push(L.decide(r3, '2b').ok, r3.decided, L.shown(r3), r3.proposed);                       // 2b from 3a: allowed, written only in `decided`
      out.push(L.decide(r2a, '2b').ok);
      const bad = L.decide(r5, '2b'); out.push(bad.ok, bad.msg, r5.decided);                       // refused on 5 (and on 0), with a message
      out.push(L.decide(L.assess({cands: [], formulaUnique: true}), '2b').ok, L.decide(L.assess({cands: [], analogs: []}, 'attributio'), '2b').ok);
      out.push(L.decide(r3, '1').ok, L.decide(r3, 'x').ok);                                        // 1 without a standard, unknown level
      out.push(L.decide(r3, '').ok, r3.decided);                                                   // cleared
      return out""")
    assert r[:4] == [True, "2b", "2b", "3a"] and r[4] is True
    assert r[5] is False and "2b" in r[6] and r[7] is None
    assert r[8] is True and r[9] is False                                                              # 4 may carry a chemical context; 0 never
    assert r[10] is False and r[11] is False and r[12] is True and r[13] is None


def test_thresholds_are_editable_stored_and_exported():
    r = lv("""const out = [L.thresholds().entropy_min]; L.setThreshold('entropy_min', .9); out.push(L.thresholds().entropy_min);
      out.push(L.assess({cands: [c(.85, 8, 2)], nScans: 3}).proposed);                             // with 0.90 an entropy of 0.85 is no longer 2a
      out.push(L.setThreshold('inesistente', 1), L.setThreshold('peaks_min', -1));
      const ex = L.exportState(); out.push(ex.format, ex.profile, ex.thresholds.entropy_min);
      L.reset(); out.push(L.thresholds().entropy_min); L.importState(ex); out.push(L.thresholds().entropy_min);
      return out""")
    assert r == [0.75, 0.9, "3a", False, False, "levels/1", "mzlab", 0.9, 0.75, 0.9]


def test_attributio_profile_cascade():
    base = "L.assess({cands: [%s], nScans: 1}, 'attributio')"
    assert lv("return " + base % "c(.9, 5, 10, 'A', 'AAAAAAAAAAAAAA-X', {cos: .75})")["proposed"] == "2a"        # cosine 0.75, 5 shared ions, 10 ppm: a valid source
    assert lv("return " + base % "c(.9, 5, 10, 'A', 'AAAAAAAAAAAAAA-X', {cos: .62})")["proposed"] == "0"         # cosine 0.62 < 0.70: not a source, nothing else
    assert lv("return " + base % "c(.9, 5, 20, 'A', 'AAAAAAAAAAAAAA-X', {cos: .75})")["proposed"] == "0"         # 20 ppm: an analog, never 2a
    assert lv("return " + base % "c(.9, 3, 10, 'A', 'AAAAAAAAAAAAAA-X', {cos: .75})")["proposed"] == "0"         # 3 shared ions < 4
    conflict = lv("return L.assess({cands: [c(.9, 5, 10, 'A', 'AAAAAAAAAAAAAA-X', {cos: .75}), c(.9, 5, 10, 'B', 'BBBBBBBBBBBBBB-X', {cos: .73})]}, 'attributio')")
    assert conflict["proposed"] == "3a" and conflict["why"] == "confirm"                                           # a name conflict: the best is ahead by less than 0.05
    near = lv("return L.assess({cands: [c(.9, 5, 10, 'A', 'AAAAAAAAAAAAAA-X', {cos: .62})]}, 'attributio')")
    assert near["decisive"].startswith("No source above the gates; the closest: A: cosine 0.62 vs 0.70 ✗")


def test_lr_profile_never_goes_above_4():
    """Unit resolution: every gate passed gives 4 (never 2a: an MS2 does not raise a level, D6 of Tabui); no source gives 4 with a unique nominal formula, else 5."""
    passed = lv("return L.assess({cands: [c(.9, 8, 100)], nScans: 3}, 'lr')")
    assert passed["proposed"] == "4" and passed["why"] == "tetto"
    assert lv("return L.assess({cands: [c(.3, 1, 500)], nScans: 3, formulaUnique: true}, 'lr')")["proposed"] == "4"
    assert lv("return L.assess({cands: [], nScans: 1}, 'lr')")["proposed"] == "5"
    assert lv("return L.assess({cands: [c(.9, 8, 2)], nScans: 3}, 'mzlab')")["proposed"] == "2a"


def test_colour_class_and_sentence_never_say_it_is():
    r = lv("return [L.cls('2a'), L.cls('0'), L.sentence('2a'), L.sentence('3a'), L.tag('3b'), L.name('5')]")
    assert r[0] == "lv-2a" and r[1] == "lv-0"
    assert r[2] == "Candidate · L2a · Probable (library)" and r[3].startswith("Candidate · L3a") and r[4] == "L3b"


def test_points_section_does_not_change_the_levels():
    """The points of the proofs (section `points`, read by crates/mzlab-feat) explain the order and never assign a level: the same cases give the same
    proposal, reason and gates with the section and without it."""
    r = run("""const cases = [];
      for (const ent of [.5, .62, .7, .8, .95]) for (const shared of [2, 4, 6, 9]) for (const dprec of [1, 4.9, 7]) for (const nScans of [1, 3]) for (const profile of ['mzlab', 'attributio'])
        cases.push([{ cands: [c(ent, shared, dprec), c(ent - .02, shared, dprec, 'B', 'BBBBBBBBBBBBBB-X')], nScans, formulaUnique: shared > 5 }, profile]);
      cases.push([{ cands: [] }, 'mzlab'], [{ cands: [], formulaUnique: true }, 'mzlab'], [{ cands: [c(.9, 8, 2)], std: { drt: .05, ent: .9, dprec: 1, name: 'S' }, nScans: 3 }, 'mzlab']);
      const run = () => cases.map(([i, p]) => { const x = L.assess(i, p); return [x.proposed, x.why, x.gates.map(g => g.txt), x.decisive]; });
      const withPoints = run(), had = !!L.data.profiles.mzlab.points; delete L.data.profiles.mzlab.points;
      console.log(JSON.stringify({ had, n: cases.length, same: JSON.stringify(withPoints) === JSON.stringify(run()) }))""")
    assert r["had"] is True and r["n"] > 200 and r["same"] is True


def test_points_section_shape():
    p = run("console.log(JSON.stringify(L.data.profiles.mzlab.points))")
    assert p["version"] == 1 and set(p["proofs"]) == {"mass", "isotopes", "MS2", "fragments", "network", "kinetics", "controls", "RT", "frequency", "external"}
    assert [g["points"] for g in p["proofs"]["mass"]["steps"]] == [2, 1] and p["proofs"]["MS2"]["steps"][0] == {"threshold": "entropy_min", "points": 3}
    assert p["proofs"]["kinetics"]["maximum"] == 0 and p["proofs"]["kinetics"]["maximum_if_weighted"] == 1           # K1: informative only
    thresholds = run("console.log(JSON.stringify(L.data.profiles.mzlab.thresholds))")
    keys = [g["threshold"] for r in p["proofs"].values() for g in r["steps"] if isinstance(g["threshold"], str)] + [r["requires"]["threshold"] for r in p["proofs"].values() if "requires" in r]
    keys += list(p["tolerances"].values())
    assert keys and all(k in thresholds for k in keys)                                                               # every named threshold exists in `thresholds`
    for r in p["proofs"].values():
        pts = [g["points"] for g in r["steps"]]
        assert pts == sorted(pts, reverse=True) and all(x >= 0 for x in pts)                                    # best step first, never negative points


def test_rust_json_is_generated_from_the_data_file():
    out = subprocess.run(["python3", str(WEB.parent.parent / "tools" / "export_levels.py"), "--verify"], capture_output=True, encoding="utf-8")
    assert out.returncode == 0, out.stderr


def test_decoy_q_of_the_best_candidate_is_a_line_of_the_reason_with_its_note():
    d = lv("const a = L.assess({ cands: [c(0.9, 6, 2, 'A', 'AAAAAAAAAAAAAA-X', { q: 0.0333 })], nScans: 3 }), b = L.assess({ cands: [c(0.9, 6, 2)], nScans: 3 }); return { a: a.lines, b: b.lines, pa: a.proposed, pb: b.proposed };")
    assert d["a"][-1].startswith("decoy q 0.03 (") and d["a"][:-1] == d["b"] and d["pa"] == d["pb"]   # a line only: the level does not move


def test_rival_is_compared_to_global_winner_even_if_its_name_matches_local_winner():
    worker = (WEB / "libreria-worker.js").read_text(encoding="utf-8")
    helpers = worker[worker.index("function libraryAlternatives("):worker.index("function unpackIndex(")]
    helpers += worker[worker.index("  const withAlt = libraryAlternatives()"):worker.index("  const rowOf =")]
    script = helpers + """
    const found = [];
    addHits(found, {ik:"AAA",name:"A",ent:.99}, "one");
    addHits(found, {ik:"AAA",name:"B",ent:.98,alt:null,
                    rivals:[{ik:"BBB",name:"B",ent:.97}]}, "two");
    console.log(JSON.stringify(withAlt(found)));
    """
    best = json.loads(subprocess.check_output(["node", "-e", script], text=True))
    assert best["name"] == "A" and best["alt"]["ik"] == "BBB"
    assert best["alt"]["lib"] == "two" and "rivals" not in best


def test_the_names_of_one_compound_are_told_as_in_rust():
    """compound_names.json: the page, the worker and the two Rust copies (compound.rs, flow_level/names.rs) read the same pairs."""
    cases = json.loads(Path(__file__).with_name("compound_names.json").read_text(encoding="utf-8"))["cases"]
    for name in ("livelli.js", "libreria-worker.js"):
        text = (WEB / name).read_text(encoding="utf-8")
        line = next(ln for ln in text.splitlines() if ln.strip().startswith("const nameKey ="))
        script = f"{line}\nconsole.log(JSON.stringify({json.dumps(cases)}.map(c => {{ const a = nameKey({{ name: c.a }}); return !!a && a === nameKey({{ name: c.b }}); }})));"
        got = json.loads(subprocess.check_output(["node", "-e", script], text=True))
        assert got == [c["same"] for c in cases], name


def test_a_candidate_that_links_two_groups_merges_them_in_both_orders():
    # B has the key of A and the name of C: A, B and C are one compound, whatever the order
    d = lv("""const A = { name: 'Alpha', ik: 'AAAAAAAAAAAAAA-X' }, B = { name: 'Gamma', ik: 'AAAAAAAAAAAAAA-Y' }, C = { name: 'Gamma', ik: 'CCCCCCCCCCCCCC-X' }, D = { name: 'Other', ik: 'DDDDDDDDDDDDDD-X' };
      const ix = l => L.groupOf(l).map(g => g.map(m => l.indexOf(m)));
      return { ab: ix([A, C, B]), ba: ix([C, A, B]), apart: ix([A, C, D]) };""")
    assert d["ab"] == [[0, 1, 2]] and d["ba"] == [[0, 1, 2]] and d["apart"] == [[0], [1], [2]]



def test_the_rows_of_a_table_below_the_gates_say_which_gate_fails():
    """libreria-sotto-soglia.js (the «What is it?» window): the words come from the gates of `assess`, so the level and the row reason never disagree."""
    code = f"""import {{ createRequire }} from 'node:module'; const require = createRequire(import.meta.url);
globalThis.window = globalThis; const store = {{}};
globalThis.localStorage = {{ getItem: k => (k in store ? store[k] : null), setItem: (k, v) => {{ store[k] = String(v); }} }};
globalThis.NOMI = require({str(WEB / 'nomi.js')!r}); require({str(WEB / 'livelli-1.js')!r}); window.LIVELLI = require({str(WEB / 'livelli.js')!r});
const cat = {{ 'lv.gate.ent': 'entropy', 'lv.gate.shared': 'shared peaks', 'lv.gate.prec': '|Δ precursor|', 'lw.below.gate': '{{label}} {{value}} (needs {{need}})', 'lw.below.tab': 'Below the gates ({{n}})', 'lw.tab.cand': 'Candidates ({{n}})', 'lw.below.row': 'Does not pass: {{why}}' }};
window.I18N = {{ t: (k, a = {{}}) => (cat[k] ?? k).replace(/\\{{(\\w+)\\}}/g, (_, n) => a[n]), fix: (v, d) => v.toFixed(d) }};
const m = await import({(WEB / 'libreria-sotto-soglia.js').as_uri()!r});
const c = (ent, shared, dprec) => ({{ ent, cos: ent - 0.05, shared, dprec, name: 'A', ik: 'AAAAAAAAAAAAAA-X' }});
const weak = [c(0.478, 2, -1.4), c(0.181, 2, -1.4)], mixed = [c(0.9, 8, 1), c(0.2, 1, 1)];
console.log(JSON.stringify({{ why: m.whyBelow(weak[0]), tab: m.tabLabel(weak), row: m.rowWhy(weak[1]), none: m.noneAbove(weak), mixed: [m.noneAbove(mixed), m.tabLabel(mixed), m.whyBelow(mixed[0]), m.noneAbove([]), m.noneAbove(undefined)], prec: m.whyBelow(c(0.9, 8, -7.25)) }}));"""
    p = subprocess.run(["node", "--input-type=module", "-e", code], check=True, capture_output=True, encoding="utf-8")
    r = json.loads(p.stdout)
    assert r["why"] == "entropy 0.48 (needs ≥ 0.75) · shared peaks 2 (needs ≥ 6)", r
    assert r["tab"] == "Below the gates (2)" and r["none"] is True and r["row"].startswith("Does not pass: entropy 0.18")
    assert r["mixed"] == [False, "Candidates (2)", "", False, False]        # one hit passes: the table stays «Candidates»
    assert r["prec"] == "|Δ precursor| 7.3 ppm (needs ≤ 5.0 ppm)", r


def test_lipid_rivals_preserve_resolution_in_both_orders():
    cases = json.loads(Path(__file__).with_name("lipid_rivals.json").read_text(encoding="utf-8"))
    result = lv("""
      const key = x => x && "AAAAAAAAAAAAAA-" + x.repeat(10) + "-N";
      return """ + json.dumps(cases) + """.map(([a,b,x,y]) => {
        const pair = [c(.98,8,2,a,key(x)), c(.98,8,2,b,key(y))];
        return [pair, pair.slice().reverse()].map(cands =>
          [L.groupOf(cands).length, L.assess({cands, nScans:3}).proposed]);
      });
    """)
    # one compound with no key and no lipid name states no structure: 3a, not 2a (#10608)
    def level(a, x, y, same):
        return "2a" if same and (x or y or re.match(r"(?i)(PC|PE|FA|Cer)[ (]", a)) else "3a"

    assert result == [[[1 if same else 2, level(a, x, y, same)]] * 2 for a, _, x, y, same in cases]


def test_worker_retains_lipid_alternatives_before_confidence_assessment():
    cases = json.loads(Path(__file__).with_name("lipid_rivals.json").read_text(encoding="utf-8"))
    worker = (WEB / "libreria-worker.js").read_text(encoding="utf-8")
    helpers = worker[worker.index("function libraryAlternatives("):worker.index("function unpackIndex(")]
    helpers += worker[worker.index("  const withAlt = libraryAlternatives()"):worker.index("  const rowOf =")]
    got = lv(helpers + """
      const key = x => x && "AAAAAAAAAAAAAA-" + x.repeat(10) + "-N";
      return """ + json.dumps(cases) + """.map(([a,b,x,y]) => {
        const pair = [c(.98,8,2,a,key(x)), c(.98,8,2,b,key(y))];
        return [pair, pair.slice().reverse()].map(([first,second]) => {
          const best = withAlt([first, first, second]);
          return best.alt ? best.alt.name === second.name && best.alt.ik === second.ik : false;
        });
      });
    """)
    assert got == [[not same] * 2 for *_, same in cases]


def test_identify_all_gives_the_structure_levels_of_the_shared_cases():
    """«Identify all» keeps the best hit and one other compound: the structure of another spectrum of the best compound must survive that cut (#10608)."""
    shared = json.loads(Path(__file__).with_name("livelli_casi.json").read_text(encoding="utf-8"))["cases"]
    cases = [c for c in shared if c["why"] == "no_structure" or "states" in c["name"]]
    assert len(cases) == 5
    worker = (WEB / "libreria-worker.js").read_text(encoding="utf-8")
    helpers = worker[worker.index("function libraryAlternatives("):worker.index("function unpackIndex(")]
    got = lv(helpers + """
      const withAlt = libraryAlternatives();
      return """ + json.dumps(cases) + """.map(k => { const b = withAlt(k.input.cands), a = L.assess({cands: [b, b.alt].filter(Boolean), nScans: 1}); return [a.proposed, a.why]; });
    """)
    assert got == [[c["level"], c["why"]] for c in cases], got
