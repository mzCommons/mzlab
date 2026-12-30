//! The `ion` group (masses, isotope patterns, what a number matches, the periodic table) and `raw isotopes`, `raw companions`, `raw profile` (a pattern checked against a peak, the ions that follow it, a time course per series; kept here, not with the other `raw` rows, for the length of that table) and the `mol` group (drawn structures).

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[
    Entry::new("raw isotopes", "mzlab-cli raw isotopes FILE... --mz M --rt A,B [--formula F [--adduct A]] [--set N=V,...] [--figure PATH]   M+1, M+2 vs formula", crate::raw_iso_cmd::iso_run)
        .schema("raw-isotopes/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw companions", "mzlab-cli raw companions FILE... --mz M --rt A,B [--mz-range LO,HI] [--list PATH] [--set N=V,...]   coeluting masses", crate::raw_cmd::comp::comp_run)
        .schema("raw-companions/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("raw profile", "mzlab-cli raw profile FILE... --mz M --rt A,B --samples PATH [--quantity area|height] [--set N=V,...] [--figure PATH] [--dry-run]   time courses", crate::raw_xic_cmd::profile::profile_run)
        .schema("raw-profile/1")
        .exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("ion mz", "mzlab-cli ion mz TEXT [--adduct A]   ion m/z, shift", crate::plain::ion_mz_cmd::run).schema("ion_mz/1").exits(&[0, 1, 2, 6]),
    Entry::new("ion ccs", "mzlab-cli ion ccs MZ --set z=N,k0=V|ccs=A   CCS or 1/K0", crate::plain::ccs_cmd::run).schema("ccs/1").exits(&[0, 2, 6]),
    Entry::new("ion peptide", "mzlab-cli ion peptide TEXT ...   peptide ions", crate::plain::peptide_cmd::run).schema("peptide/1").exits(&[0, 2, 6]),
    Entry::new("ion pattern", "mzlab-cli ion pattern FORMULA ADDUCT [--mass MZ]   isotope pattern", crate::ion_pattern_cmd::run).schema("ion_pattern/1").exits(&[0, 1, 2, 6]),
    Entry::new("ion simulate", "mzlab-cli ion simulate FILE.json|- [--out PATH]   synthetic isotope spectrum", crate::ion_pattern_cmd::simulate::run).schema("isotope-simulation/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("ion fit", "mzlab-cli ion fit SPEC.json|- [--set N=V,...]   pattern vs spectrum", crate::ion_pattern_cmd::fit::run).schema("iso-fit/1").exits(&[0, 1, 2, 4]),
    Entry::new("ion formula", "mzlab-cli ion formula MZ   formulas of an m/z", crate::plain::ion_composition_cmd::run).exits(&[0, 2, 4, 6]),
    Entry::new("ion glycan", "mzlab-cli ion glycan (MZ [--spectrum FILE|-] [--set N=V...] | --request F)   glycans of an m/z", crate::plain::ion_glycan_cmd::run).schema("glycan/1").exits(&[0, 2, 4, 6]),
    Entry::new("ms2 annotate", "mzlab-cli ms2 annotate (FORMULA --spectrum FILE|- [--adduct A] | --request F)   MS2 peak formulas", crate::plain::ms2_annotate_cmd::run_cmd).schema("ms2-annot/1").exits(&[0, 2, 4, 6]),
    Entry::new("ms2 checks", "mzlab-cli ms2 checks (MZ --ms1 FILE|- | --request F)   purity", crate::plain::ms2_checks_cmd::run_cmd).schema("querychecks/1").exits(&[0, 2, 4, 6]),
    Entry::new("ion read", "mzlab-cli ion read TEXT [--set N=V...]   reads text or rows", crate::plain::ion_read_cmd::run).schema("read/1").exits(&[0, 2, 4, 6]),
    Entry::new("ion match", "mzlab-cli ion match X [--tables F --spectrum F|-] [--set hr=1 z=N]   what X may be", crate::plain::match_mz_cmd::run).schema("mz-match/1").exits(&[0, 2, 4, 6]),
    Entry::new("search", "mzlab-cli search TEXT [--table FILE] [--set N=V...]   search box", crate::plain::search_cmd::run).schema("search/1"),
    Entry::new("search commands", "mzlab-cli search commands TEXT --items FILE|- [--recent IDS]   command search", crate::plain::search_commands_cmd::run).schema("cmd-fuzzy/1").exits(&[0, 1, 2, 4]),
    Entry::new("search peptides", "mzlab-cli search peptides FILE --fasta F ...   peptides from MS2", crate::plain::peptide_search_cmd::run).schema("peptide-search/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("search glyco", "mzlab-cli search glyco FILE --fasta F ...   N-glycopeptides", crate::plain::glycopeptide_search_cmd::run).schema("glycopeptide-search/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("ion elements", "mzlab-cli ion elements   periodic table", crate::plain::elements_cmd::run).schema("elements/1").exits(&[0, 2, 6]),
    Entry::new("mol label", "mzlab-cli mol label REQ.json|-   formula, masses", crate::mol_label_cmd::run).schema("label/1").exits(&[0, 2, 4, 6]),
    Entry::new("mol anal", "mzlab-cli mol anal REQ.json|-   mass, isotopes", crate::mol_label_cmd::run_anal).schema("analysis/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol check", "mzlab-cli mol check REQ.json|-   drawing faults", crate::plain::mol_check_cmd::run).schema("check/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol cip", "mzlab-cli mol cip REQ.json|-   R/S and E/Z", crate::plain::mol_cip_cmd::run).schema("cip/1").exits(&[0, 2, 4, 6]),
    Entry::new("mol fukui", "mzlab-cli mol fukui REQ.json|-   Fukui indices", crate::plain::mol_fukui_cmd::run).schema("fukui-fixed/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol sites", "mzlab-cli mol sites SITES.json --reactivity REATT.json [--json]   sites vs reactivity", crate::plain::mol_fukui_sites_cmd::run).schema("fukui-sites/1").exits(&[0, 2, 4, 6]),
    Entry::new("mol measure", "mzlab-cli mol measure REQ.json|-   logP, TPSA, H-bonds", crate::plain::mol_measure_cmd::run).schema("descriptors/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol parent", "mzlab-cli mol parent SPEC [--set N=V...]   parent card", crate::plain::mol_parent_cmd::run).schema("parent/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("mol parent-ms2", "mzlab-cli mol parent-ms2 FILE [--scan N] [--card CARD]   card MS2 check", crate::plain::mol_parent_ms2_cmd::run).schema("parentms2/1").exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("mol hilite", "mzlab-cli mol hilite REQ.json|-   evidence colors", crate::plain::mol_hilite_cmd::run).schema("highlight/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol frag-atoms", "mzlab-cli mol frag-atoms REQ.json|-   atoms of MS2 peaks", crate::plain::mol_frag_atoms_cmd::run).schema("frag-atoms/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol biot", "mzlab-cli mol biot SPEC|OUT.csv   BioTransformer list", crate::plain::mol_biot_cmd::run).exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol sel", "mzlab-cli mol sel REQ.json|-   masses, rings", crate::plain::mol_sel_cmd::run).schema("selection/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol link", "mzlab-cli mol link REQ.json|-   database URLs", crate::plain::mol_link_cmd::run).schema("link/1").exits(&[0, 2, 4, 6]),
    Entry::new("mol draw", "mzlab-cli mol draw SPEC [--format molfile|scene|ket|cdxml|svg|png] [--set N=V...]   drawing formats", crate::plain::mol_draw_cmd::run).exits(&[0, 1, 2, 4, 5, 6]),
    Entry::new("mol export", "mzlab-cli mol export MOLFILE|-   .mol or .sdf", crate::plain::mol_export_cmd::run).exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol open", "mzlab-cli mol open FILE|- [--check]   editor text", crate::plain::mol_open_cmd::run).schema("open/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol cut", "mzlab-cli mol cut MOLFILE|- --set bonds=A-B[,...] [--set N=V...]   bond-cut pieces", crate::mol_cut_cmd::run).schema("cut/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol mech", "mzlab-cli mol mech REQ.json|-   arrow check", crate::plain::mol_mech_cmd::run).schema("mechanism/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol product", "mzlab-cli mol product REQ.json|-   MS2 structures", crate::plain::mol_product_cmd::run).schema("tp-structures/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol find", "mzlab-cli mol find QUERY [--db FILE]   compounds", crate::plain::mol_find_cmd::run).schema("mol-find/1").exits(&[0, 1, 2, 4, 6]),
    Entry::new("mol search", "mzlab-cli mol search --sub QUERY TARGET...   substructures", crate::mol_search_cmd::run).exits(&[0, 1, 2, 4, 6]),
];
