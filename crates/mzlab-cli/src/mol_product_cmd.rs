//! `mzlab-cli mol product REQUEST.json|- [--out PATH]`: the `tp-structures/1` of a transformation product (every structure the change can give, with the
//! probability its MS2 leaves it), byte for byte what the site and the app compute.

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol product: the structures a transformation product can have and what its MS2 says of them, as JSON (tp-structures/1).

usage: mzlab-cli mol product REQUEST.json|- [--out PATH]

  REQUEST.json  {\"smiles\": the parent, \"change\": \"+O\" (or \"-CH2\", \"-2H\", \"Cl->OH\", ...) or \"product\": its formula,
                \"ms2\": [[MZ, INTENSITY], ...] of the product, \"parent_ms2\": the same of the parent, \"positive\": true|false,
                \"resolution\": \"high\"|\"unit\"}: only smiles and the change are needed; [M+H]+ or [M-H]- precursors; - reads the
                standard input
  --out PATH    write there instead of the standard output

The answer is {\"schema\": \"tp-structures/1\", \"product\", \"positive\", \"resolution\", \"peaks\", \"answer\", \"zone\", \"structures\", \"evidence\"}.
answer is structure (one at 0.9 or more, high resolution only), zone (one part of the parent at 0.9 or more), open (the spectra do not
decide) or none (reason: change = not a change this command writes, site = no place for it in this parent). structures go from the most
to the least probable: {smiles, kinds, atoms, probability, kept, unstable}; kept marks those that together hold 95% of the probability.
atoms are 0-based positions in the SMILES of the parent. evidence lists the peaks that say most, for (+) or against (-), in log odds.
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
