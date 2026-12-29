//! The structural evidence of a product on every route of the engine that carries it (#8984), on invented rows of a textbook molecule (4-ethylphenol, `+O`)
//! made by the real position engine. Native code and the `.wasm` run these same functions, so one check here holds for both. For each case: the `site` the
//! engine wrote (classes with the excluded ones, counts for and against, reasons) is what `tp-evidence/1` carries and what `sites/1` is read from;
//! the drawing and the atom overlay say a position only when the engine declared one (`site`, `region`), never from a lone class.

use mzlab_core::elements::parse_formula;
use mzlab_core::json::{parse, round, Out, Value};
use mzlab_feat::chem::positions::{expected_fragments, sites, Peak, Pol};
use mzlab_feat::flow_scheme::evidence_json;
use mzlab_feat::interp::redraw::render_text;
use mzlab_feat::interp::site::{analyse_with, candidates, Facts, SiteParams};
use mzlab_feat::interp::site_json::site_json;
use mzlab_feat::interp::store::append;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};

const PHENOL: &str = "CCc1ccc(O)cc1";
const FACTS: Facts = Facts {
    scans: 3,
    clean: 3,
    isomers: "single",
    has_reference: true,
};

/// The peaks the cleavages of the candidate sites of `atoms` predict, as the block writes the consensus.
fn peaks(atoms: &[usize]) -> Vec<Peak> {
    let mol = mzlab_feat::chem::graph::Mol::parse(PHENOL).unwrap();
    let all = sites(&mol, "+O").unwrap();
    let mut p: Vec<Peak> = vec![];
    for a in atoms {
        let site = all.iter().find(|x| x.atom == *a).unwrap();
        for (i, f) in expected_fragments(&mol, site, Pol::Pos).iter().enumerate() {
            p.push(Peak {
                mz: round(f.mz, 4),
                inten: round(100.0 - i as f64, 1),
            });
        }
    }
    p.sort_by(|a, b| a.mz.total_cmp(&b.mz));
    p.dedup_by(|a, b| (a.mz - b.mz).abs() < 1e-6);
    p
}

fn site_of(p: &[Peak], facts: &Facts) -> String {
    let c = candidates(
        PHENOL,
        &parse_formula("C8H10O").unwrap(),
        &parse_formula("C8H10O2").unwrap(),
    )
    .unwrap();
    site_json(&analyse_with(
        &c,
        p,
        Pol::Pos,
        facts,
        None,
        &SiteParams::default(),
    ))
}

fn row(id: u32, site: &str) -> (u32, String) {
    let mut o = Out::default();
    o.raw("{\"schema\":\"interp/1\",\"id\":").int(i64::from(id));
    o.raw(",\"parent\":{\"smiles\":\"CCc1ccc(O)cc1\",\"atom_count\":9}");
    o.raw(",\"change\":{\"delta\":\"+O\",\"neutral_formula\":\"C8H10O2\",\"ion_formula\":\"C8H11O2\",\"ppm\":0.1,\"source\":\"rule\",\"alternatives\":[]}");
    o.raw(",\"site\":")
        .raw(site)
        .raw(",\"drawing\":null,\"hidden\":null}");
    (id, o.0)
}

/// A `.mzfeat` with the parent and one product per site text.
fn file(sites: &[String]) -> Vec<u8> {
    let n = sites.len() + 1;
    let mut t = Aligned::with_capacity(1, n);
    for r in 0..n {
        t.mz.push(100.0 + r as f64);
        t.rt.push(1.0);
        t.area.push(1e5);
        t.height.push(1e4);
        t.apex_rt.push(1.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let mut status = vec![ST_TP; n];
    status[0] = ST_PARENT;
    t.tp = TpBlock {
        status,
        notes: vec![0; n],
        via: vec![0; n],
        kinship: vec![0; n],
        parent_row: 0,
        ..TpBlock::default()
    };
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let rows: Vec<(u32, String)> = sites
        .iter()
        .enumerate()
        .map(|(i, s)| row(i as u32 + 2, s))
        .collect();
    let mut out = Vec::new();
    let meta = "{\"version\":1,\"parent\":{\"ion_formula\":\"C8H11O\",\"mz\":100.0}}";
    append(
        &mut Slice(&bytes),
        bytes.len() as u64,
        &mut out,
        meta,
        &rows,
    )
    .unwrap();
    out
}

/// One case: (name, site text, confidence, atoms of the overlay, `uncertainty` of the drawing).
type Case = (
    &'static str,
    String,
    &'static str,
    Option<Vec<usize>>,
    &'static str,
);

/// The invented cases, one per kind of answer the engine gives.
fn cases() -> Vec<Case> {
    let none = Facts { scans: 0, ..FACTS };
    let (p1, p3) = (peaks(&[1]), peaks(&[3]));
    let mix = |k: usize| {
        let mut m: Vec<Peak> = p1[..k].iter().chain(&p3[..k]).cloned().collect();
        m.sort_by(|a, b| a.mz.total_cmp(&b.mz));
        m
    };
    let ring = vec![2, 3, 4, 5, 7, 8]; // the whole ring, the zone the engine named
    vec![
        (
            "one site",
            site_of(&p1, &FACTS),
            "site",
            Some(vec![1]),
            "none",
        ),
        ("a zone", site_of(&p3, &FACTS), "region", Some(ring), "zone"),
        // too few fragments, yet one class is still marked supported: not a position
        (
            "few fragments, one class supported",
            site_of(&mix(3), &FACTS),
            "cannot_say",
            None,
            "whole",
        ),
        // the fragments of two isomers mixed: every class has a peak against it
        (
            "every class excluded",
            site_of(&mix(6), &FACTS),
            "cannot_say",
            None,
            "whole",
        ),
        ("no MS2", site_of(&p1, &none), "cannot_say", None, "whole"),
    ]
}

/// `uncertain` is rare in practice, so its row is written by hand: two live classes, one excluded, with the counts for and against.
const UNCERTAIN: &str = r#"{"transform":"+O","confidence":"uncertain","reasons":[],"source":"cuts","informative":4,"margin":0.5,"classes":[{"id":0,"kind":"aliphatic_oh","status":"supported","atoms":[1],"group":"chain A","n_support":2,"n_against":0,"support":0.6},{"id":1,"kind":"aromatic_oh","status":"supported","atoms":[3,4,7,8],"group":"ring A","n_support":2,"n_against":0,"support":0.4},{"id":2,"kind":"aliphatic_oh","status":"excluded","atoms":[0],"group":"chain A","n_support":0,"n_against":2,"support":0}],"region":null,"retained":null,"proposal":{"sublevel":"3b","why":"many_classes_left"}}"#;

fn sites_doc(rows: &[String]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, s)| format!("{{\"id\":{},\"recomputed\":false,\"site\":{s}}}", i + 2))
        .collect();
    format!(
        "{{\"schema\":\"sites/1\",\"parent\":\"{PHENOL}\",\"rows\":[{}]}}",
        rows.join(",")
    )
}

fn atoms_of(v: &Value) -> Vec<usize> {
    v.arr().iter().map(|a| a.f64().unwrap() as usize).collect()
}

/// The cases and what each route writes for them: the rows of `tp-evidence/1` and the drawings of `redraw`.
fn trip() -> (Vec<Case>, Value, Value) {
    let mut all = cases();
    all.push((
        "two live classes",
        UNCERTAIN.to_string(),
        "uncertain",
        None,
        "whole",
    ));
    let texts: Vec<String> = all.iter().map(|c| c.1.clone()).collect();
    let evidence = evidence_json(&file(&texts)).unwrap();
    let drawings = render_text(sites_doc(&texts).as_bytes(), PHENOL.as_bytes()).unwrap();
    (
        all,
        parse(evidence.as_bytes()).unwrap(),
        parse(drawings.as_bytes()).unwrap(),
    )
}

#[test]
fn every_route_keeps_the_alternatives_and_says_a_position_only_when_declared() {
    let (all, evidence, drawings) = trip();
    let (rows, pictures) = (
        evidence.get("rows").unwrap().arr(),
        drawings.get("rows").unwrap().arr(),
    );
    assert_eq!(rows.len(), all.len());
    for (i, (name, text, confidence, overlay, uncertainty)) in all.iter().enumerate() {
        let said = parse(text.as_bytes()).unwrap();
        // the evidence carries the site the engine wrote, byte for byte as a document: classes with the excluded ones, counts, reasons
        assert_eq!(rows[i].get("site"), Some(&said), "{name}: site");
        assert_eq!(
            said.get("confidence").unwrap().str(),
            Some(*confidence),
            "{name}"
        );
        // the overlay on the parent: only for `site` and `region`, never for a lone supported class of another answer
        let mapping = rows[i].get("parent_mapping").unwrap();
        match overlay {
            Some(atoms) => {
                assert_eq!(
                    mapping.get("kind").unwrap().str(),
                    Some(*confidence),
                    "{name}: mapping"
                );
                assert_eq!(
                    &atoms_of(mapping.get("atoms").unwrap()),
                    atoms,
                    "{name}: mapping atoms"
                );
            }
            None => assert!(mapping.is_null(), "{name}: no overlay"),
        }
        // the drawing says no position beyond the declared one
        let drawing = pictures[i].get("drawing").unwrap();
        assert_eq!(
            drawing.get("uncertainty").unwrap().str(),
            Some(*uncertainty),
            "{name}: drawing"
        );
    }
}

#[test]
fn a_row_has_the_keys_of_the_schema_and_keeps_its_excluded_classes_and_reasons() {
    let (_, evidence, _) = trip();
    let rows = evidence.get("rows").unwrap().arr();
    // the schema of `tp-evidence/1` names the keys of every row
    let schema =
        parse(include_bytes!("../../../docs/schemi/tp-evidence-1.json").as_slice()).unwrap();
    let required: Vec<&str> = schema
        .get("properties")
        .unwrap()
        .get("rows")
        .unwrap()
        .get("items")
        .unwrap()
        .get("required")
        .unwrap()
        .arr()
        .iter()
        .map(|k| k.str().unwrap())
        .collect();
    for row in rows {
        let Value::Obj(fields) = row else {
            panic!("a row is an object")
        };
        let mut keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
        keys.sort_unstable();
        let mut want = required.clone();
        want.sort_unstable();
        assert_eq!(keys, want);
    }
    // the excluded classes and the reasons are still there after the whole trip
    let classes = |i: usize| {
        rows[i]
            .get("site")
            .unwrap()
            .get("classes")
            .unwrap()
            .arr()
            .len()
    };
    assert_eq!(
        (classes(0), classes(3), classes(4), classes(5)),
        (3, 3, 0, 3)
    );
    assert_eq!(
        rows[4].get("site").unwrap().get("reasons").unwrap().arr()[0].str(),
        Some("no_ms2")
    );
}

fn confidence(site: &str) -> String {
    let v = parse(site.as_bytes()).unwrap();
    v.get("confidence").unwrap().str().unwrap().to_string()
}

#[test]
fn the_cases_are_the_answers_they_say() {
    for (name, text, confidence_said, ..) in cases() {
        assert_eq!(confidence(&text), confidence_said, "{name}");
    }
}
