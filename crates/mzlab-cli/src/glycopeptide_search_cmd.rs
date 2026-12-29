//! `mzlab-cli search glycopeptides FILE --fasta F`: N-glycopeptides, with the peptide, the composition and the site each judged by its own ions
//! (`mzlab_core::pepsearch::glyco`). The arguments are read by `peptide_search_cmd.rs`.

use crate::plain::peptide_search_cmd::{search, Kind};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli search glycopeptides: the N-glycopeptides of a FASTA file in the MS2 spectra of a data-dependent run. Peptide, glycan composition and site have each their own evidence.

usage: mzlab-cli search glycopeptides FILE --fasta F [--glycans human|mammal|LIST] [--set NAME=VALUE...] [--threads N] [--sample ID] [--format json|csv] [--out PATH]

  FILE                 a run in any format mzLab opens, positive, with marker ions in its spectra (HCD, EThcD)
  --fasta F            the proteins, plain or .gz. The search makes its own decoys
  --glycans human      compositions made by rule without NeuGc (default); mammal has NeuGc too
  --glycans LIST       a text file, one composition on each line: Hex5HexNAc4NeuAc2 or HexNAc(4)Hex(5)NeuAc(2). A glycan that is not in the list is not found
  --set motif=NXS/T    where a glycan can be: NXS/T (default, X not proline), NXS/T/C, or N for every asparagine, a control of the sites
  --set enzyme=NAME    trypsin (default), trypsin/p, lys-c, arg-c, glu-c, asp-n, chymotrypsin
  --set missed=N       cuts the enzyme may have missed (default 2)
  --set length=A-B     residues of a peptide (default 6-40)
  --set fixed=RULES    modifications always there (default Carbamidomethyl@C), or none
  --set variable=RULES modifications that may be there (default 'Oxidation@M;Acetyl@protein:N-term')
  --set maxvar=N       variable modifications on one peptide (default 2, at most 4)
  --set prec=T         precursor tolerance (default 10ppm; 0.5Da when the survey scans are at unit resolution)
  --set frag=T         fragment tolerance (default 20ppm; 0.5Da when the MS2 scans are at unit resolution)
  --set isotopes=N     the selected peak may be up to N 13C above the first (default 3)
  --set charges=A-B    tried when the file does not say the charge (default 2-6)
  --set series=LIST    fragment series (default b,c,y,z.; c and z only in spectra made with electrons)
  --set depth=N        tallest peaks used in each 100 m/z (default 12)
  --set minions=N      peptide ions a match needs (default 4)
  --set q=RATE         the highest error rate listed, for the peptide and for the glycan (default 0.01)
  --set decoys=1       list the decoys too
  --set table=glycopeptides with --format csv: one line for each peptide with its glycan, not for each spectrum
  --threads N          default all the processors; the answer does not change
  --sample ID          the sample of a file that holds several
  --format csv         a table instead of the JSON
  --out PATH           write there instead of the standard output

One NAME=VALUE for each --set.
output  glycopeptide-search/1: settings and counts, then `glycopeptides` and `matches` (each spectrum). peptide_q and glycan_q are two error rates.
        composition: single, or open with the other compositions that explain the spectrum about as well. It is a composition, not a structure.
        site: rule (one N-X-S/T only: the rule says it, not the spectrum), ions (the ions choose it) or open (one of these).
Not found: O-glycans, two glycans on one peptide (their sum may be), spectra without marker ions (ETciD, CID).
exit codes: 0 ok, 1 no MS2 scans or no peptide with a site, 2 usage, 4 a file missing or unreadable (a list with what is not a composition too), 5 a sample the file does not have, 6 the output cannot be written";

const KIND: Kind = Kind {
    name: "search glycopeptides",
    help: HELP,
    sets: &[
        "motif", "enzyme", "missed", "length", "fixed", "variable", "maxvar", "prec", "frag",
        "isotopes", "charges", "series", "depth", "minions", "q", "decoys", "table",
    ],
    glycans: true,
};

pub fn run(args: Vec<String>) -> Outcome {
    search(args, &KIND)
}

#[cfg(test)]
#[path = "glycopeptide_search_cmd_tests.rs"]
mod tests;
