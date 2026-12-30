//! `mzlab-cli mol product REQUEST.json|- [--out PATH]`: the `tp-structures/1` of a transformation product (every structure the change can give, with the
//! probability its MS2 leaves it), byte for byte what the site and the app compute.

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol product: the structures a transformation product can have and what its MS2 says of them, as JSON (tp-structures/1).

usage: mzlab-cli mol product REQUEST.json|- [--out PATH]

  REQUEST.json  {\"smiles\": the parent, \"change\": \"+O\" (or \"-CH2\", \"-2H\", \"Cl->OH\", ...) or \"product\": its formula,
                \"ms2\": [[MZ, INTENSITY], ...] of the product, \"parent_ms2\": the same of the parent, \"positive\": true|false,
                \"resolution\": \"high\"|\"unit\"}: only smiles and the change are needed; [M+H]+ or [M-H]- precursors;
                \"pieces\": true adds which piece of each structure kept explains each peak; \"hypothesis\": true adds the hypothesis
                (below); \"detail\": true adds detail (below); \"ion_evidence\": true (or {\"parent\": SCAN, \"product\": SCAN, \"replicates\": [SCAN + \"ms2\", ...]}, SCAN = {method,
                instrument, energy, energy_unit \"ev\"|\"nce\", purity, mz_low, mz_high, min_rel, scan}; a replicate is another MS2 of
                the product and needs its scan and its ms2) adds ion_evidence (below); \"loss_groups\": true adds loss_groups (below); \"where\": true adds where (below); - reads the standard input
  --out PATH    write there instead of the standard output

The answer is {\"schema\": \"tp-structures/1\", \"product\", \"positive\", \"resolution\", \"peaks\", \"answer\", \"zone\", \"structures\", \"evidence\",
\"next\", \"same_mass\"}.
answer is structure (one at 0.9 or more, high resolution only), zone (one part of the parent at 0.9 or more), open (the spectra do not
decide) or none (reason: change = not a change this command writes, site = no place for it in this parent). structures go from the most
to the least probable: {smiles, kinds, atoms, probability, kept, unstable}; kept marks those that together hold 95% of the probability.
atoms are 0-based positions in the SMILES of the parent. evidence lists the peaks that say most, for (+) or against (-), in log odds.
next names what could separate the structures kept (accurate_mass, product_ms2, parent_ms2, look_for_ions, deuterium_exchange, standard),
decisive or useful. same_mass, at unit resolution, lists the other changes with the same nominal mass (steps: 1 or 2 changes).
With pieces: spectra lists the peaks used; the first 12 structures kept also have change (its atoms the change touched), unexplained
(the share of the signal of the product no piece explains) and explains
({of, peak, log_odds over the average of the other structures} and, when a piece explains the peak, formula, error, hydrogens, cuts,
atoms, as 0-based positions in its smiles).
With hypothesis: hypothesis says in tier whether the spectra decide (answer, with zone), only order the zones (hypothesis: zones in order, each with
rank, atoms, structures and the peaks for and against it) or do not (none, with reason: no_ms2, nothing_separates, change_not_ordered). The answer
is the same with or without it. It is a hypothesis, not a probability: with none the zones have no rank.
With detail: one record per product with only what the evidence supports: delta (change of mass, Da), composition {formula, from: change|formula},
level (answer, hypothesis or none, with reason when none), zone (atoms; the zones that tie for first when hypothesis), structure (only when the answer is
one), alternatives [{smiles, atoms, status: leading|kept|excluded, reasons, ion}] and more. Reasons: not_separable (kept), contradicted_by_ion (names an
ion of the product), no_separating_ion, unstable_by_rule (a fixed rule, not a measure). It names no structure first unless the answer is one.
With ion_evidence: status says whether the two MS2 were measured alike (comparable, incomparable or unassessable, with reasons naming what is missing
or differs), and each strong ion of the parent is retained, shifted by the change or unobserved with the cause it may be missing. It changes no probability.
scans gives the scan IDs given. Isotope peaks of one ion share a group and count once in counts. One pair never makes an absence diagnostic (cause matched_absent):
consensus of each ion reads it over the product scans that have an ID: observed, reproducibly_missing (two or more distinct comparable scans, all without the ion),
disagreement or unassessable.
With loss_groups: the product's own MS2 read as if its precursor had the formula given (an assumption, never evidence: basis assumed_formula, if_formula).
Each arc from that precursor whose fragment formula the strict window alone picks and that a cited rule of fragrules/1 names lists the rule, the groups
it needs and, per group, the other ions of the spectrum that a rule other than a loss of water, ammonia or carbon dioxide ties to it. A loss never
fixes a group or a site. High resolution only; without it, or without an MS2, the key says skipped. It changes no probability.
With where (high resolution, both MS2, ions at the same m/z in the product): stays holds the atoms of the parent that three ions kept in the product have in their
pieces, changes the atoms of the pieces of the ions the product holds moved by the change (never an atom of stays), each empty when its zone is more than 60% (stays)
or 80% (changes) of the atoms; ions lists each ion placed (outcome retained or shifted, parent_mz, atoms) and lost is the formula a loss took away. A piece is an
assignment, not a proof: it says where the change can be, never how. skipped names why there is nothing. It changes no probability.
Exact positions on one ring (ortho, meta, para) are rarely told apart by MS2: they stay together in the list.";

pub fn run(args: Vec<String>) -> Outcome {
    crate::emit::request(args, HELP, "mol product", |text| {
        mzlab_feat::chem::tp_structures::structures_json(text)
            .map_err(|e| Outcome::fail(&e.to_string()))
    })
}

#[cfg(test)]
#[path = "mol_product_tests.rs"]
mod tests;
