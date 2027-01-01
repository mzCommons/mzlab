//! The one table of exit codes of `mzlab-cli` and the one function that maps an engine error key onto it.
//! Every command, `error/1` and the docs take their codes from here.

/// Everything went well.
pub const OK: u8 = 0;
/// A data or domain error; outputs that could be written were written.
pub const DATA: u8 = 1;
/// A usage error: unknown command or option, a value that does not parse.
pub const USAGE: u8 = 2;
/// A plan, schema or integrity error (a plan that is not valid, a fingerprint that does not match).
pub const INTEGRITY: u8 = 3;
/// An input that is missing or unreadable.
pub const INPUT: u8 = 4;
/// A selector (sample, channel, node, step instance) that names nothing.
pub const SELECTOR: u8 = 5;
/// An output that cannot be written, or an external source that failed.
pub const OUTPUT: u8 = 6;
/// A bug of `mzlab-cli` itself: the program panicked (`err.run.internal`); only the panic hook answers with it.
pub const INTERNAL: u8 = 7;
/// An input that is still being written (a `.wiff` pair whose size changes): nothing was read; try again when the acquisition has ended.
pub const GROWING: u8 = 8;
/// A run that stopped at its `--max-runtime`: whole steps are written, the rest runs again from the cache.
pub const TIMEOUT: u8 = 9;

const INPUT_KEYS: &[&str] = &[
    "err.pepdia.column",
    "err.pepsearch.fasta",
    "err.pepsearch.glycan",
    "err.proteins.design",
    "err.proteins.designFile",
    "err.proteins.designRun",
    "err.proteins.impurities",
    "err.iso.fit.input",
    "err.deconv.input",
    "err.cli.input.missing",
    "err.dam.unreadable",
    "err.cli.rawcomp.list",
    "err.export.read",
    "err.cli.input.twice",
    "err.tablediff.table",
    "err.cli.file",
    "err.flow.io",
    "err.flow.input.missing",
    "err.flow.input.sha",
    "err.session.fileNotFound",
    "err.normative.input",
    "err.msp.only",
    "err.msp.empty",
    "err.msp.size",
    "err.msn.rules.document",
    "error.badIndex",
    "err.cli.answer",
    "err.compare.input",
    "err.compare.duplicate",
    "err.compare.noiseIndex",
    "err.pfas.input",
    "err.bp4nta.input",
    "err.bp4nta.field",
    "err.kinclass.noTreated",
    "err.trend.points",
    "err.quant.targets.table",
    "err.quant.targets.empty",
    "err.quant.targets.noFiles",
    "err.llm.structure.task",
    "err.llm.structure.answer",
    "err.cli.libdefault.catalogue",
    "err.cli.libdefault.https",
    "err.sirius.empty",
    "err.sirius.ms",
    "err.publink.missing",
    "err.publink.closed",
    "err.publink.empty",
    "lib.err.io",
    "lib.err.corrupt",
    "lib.err.archive",
    "lib.err.version",
];
const OUTPUT_KEYS: &[&str] = &[
    "err.cli.out",
    "err.cli.run.busy",
    "err.normative.io",
    "err.normative.fetch",
    "err.normative.large",
    "err.normative.parse",
    "err.pack.exists",
    "err.sirius.closed",
    "err.sirius.login",
    "err.sirius.api",
    "err.sirius.other",
    "err.publink.net",
    "err.publink.busy",
    "err.publink.answer",
    "err.publink.damaged",
    "err.publink.whole",
];
const SELECTOR_KEYS: &[&str] = &[
    "err.publink.file",
    "err.publink.notZip",
    "err.pack.flowTable",
    "err.sample.unknown",
    "err.function.unknown",
    "err.compare.selector",
    "error.rowNotFound",
    "err.channel.unknown",
    "err.raw.ms2.precursor",
    "err.scan.unknown",
    "err.spec.injection",
    "err.parent.scan",
    "err.scan.level",
    "err.scan.precursors",
    "err.spectrum.compare.precursors",
    "err.spectrum.compare.precursor",
    "err.msn.node",
    "err.mol.draw.not_found",
    "err.mol.draw.not_found_bare",
    "err.name.several",
    "err.flow.step.unknown",
    "err.cli.command.unknown",
    "err.cli.find.none",
    "err.cli.recipe.unknown",
    "err.cli.schema.unknown",
    "err.flow.instance",
    "err.llm.tool.unknown",
    "err.mcp.review.unknown",
];
const INTEGRITY_PREFIXES: &[&str] = &[
    "err.layout.",
    "err.flow.format",
    "err.flow.json",
    "err.flow.key.",
    "err.flow.shape",
    "err.flow.check",
    "err.flow.lineage",
    "err.flow.port.",
    "err.flow.param.unknown",
    "err.flow.algorithm.unknown",
    "err.flow.preset.unknown",
    "err.flow.ref.",
    "err.flow.instance.",
    "err.flow.step",
    "err.flow.input.",
    "err.flow.unknownStep",
    "err.manint.windows",
    "err.mzrun.",
    "err.mcp.review.stale",
    "err.design.",
    "err.llm.eval.case",
    "err.llm.replay.format",
    "err.normative.pin",
    "err.normative.sources",
    "err.pack.",
    "err.zip.",
    "err.union.table",
    "err.union.empty",
    "err.union.request",
    "err.pair.table",
    "err.pair.empty",
    "err.pair.request",
    "err.suspects.registry",
    "err.suspects.empty",
    "err.ms2links.table",
    "err.pillars.table",
    "err.semi.table",
    "err.lipid.standards",
    "err.card.decisions",
    "err.card.uv",
    "err.tags.read",
    "err.tags.word",
    "err.attrib.read",
    "err.attrib.level",
    "err.attrib.return",
    "err.oplog.actor",
];
const DATA_KEYS: &[&str] = &[
    "err.pepdia.empty",
    "err.pepdia.noDia",
    "err.pepsearch.noMs2",
    "err.proteins.reporters",
    "err.pepsearch.empty",
    "error.tpNoBlock",
    "err.tree.noPath",
    "err.pda.none",
    "err.mobility.none",
    "err.image.none",
    "err.tablems2.none",
    "err.dad.msNoLevel",
    "err.dad.msRange",
    "err.dad.msEmpty",
    "err.dad.delayShort",
    "err.dad.delayNoPeaks",
    "err.flow.cancelled",
    "err.run.data",
    "err.zip.noKnown",
    "err.zip.tooBig",
    "err.export.invalid",
    "err.pfas.empty",
    "err.raw.xic.rows",
    "err.llm.eval.loop",
    "err.llm.replay.mismatch",
    "err.llm.replay.exhausted",
    "err.spectrum.minus",
    "err.spectrum.rebin.hr",
    "err.deconv.unit",
    "err.spectrum.compare.empty",
    "err.noise.noBackground",
    "error.polpair.files",
    "err.tablediff.files",
    "err.flow.review.user_decision",
    "err.sirius.refused",
    "err.sirius.count",
    "err.sirius.which",
    "err.sirius.noresult",
];

/// The input keys of `chem_code`.
const CHEM_INPUT_KEYS: &[&str] = &[
    "error.label.request",
    "error.anal.request",
    "error.check.request",
    "error.check.molfile",
    "error.cip.request",
    "error.cip.molfile",
    "error.descr.request",
    "error.descr.molfile",
    "error.open.request",
    "error.fragAtoms.request",
    "error.hilite.request",
    "error.hilite.molfile",
    "error.link.request",
    "error.sel.request",
    "error.sdf.molfile",
    "error.grafo.molfile",
    "error.grafo.mech.request",
    "error.tpStructures.request",
    "error.sub.db",
    "error.sub.column",
    "err.search.request",
    "err.mol.draw.db",
    "err.mol.draw.molfile",
    "err.mol.draw.request",
    "error.fukui.request",
    "error.fukui.parse",
];

/// The chemistry keys that are not usage, one rule: content that cannot be read (a request, a molfile, a structure list) is input (4); a valid
/// request the chemistry cannot satisfy, or one over a size limit (`*.tooBig`, `error.sub.dbSize`), is data (1); formula, adduct and SMILES
/// syntax of an argument or option falls through to usage (2).
fn chem_code(key: &str) -> Option<u8> {
    const CHEM_DATA_KEYS: &[&str] = &[
        "err.formula.mzLow",
        "err.formula.noIon",
        "err.iso.element",
        "err.iso.adductTooMany",
        "err.iso.massLow",
        "error.grafo.delta.neg",
        "error.grafo.tooBig",
        "error.grafo.element",
        "err.mol.draw.element",
        "error.grafo.mixture",
        "error.grafo.ring",
        "error.grafo.mech.atom",
        "error.grafo.cut.bond",
        "error.grafo.cut.aromatic",
        "error.grafo.cut.order",
        "error.grafo.cut.radical",
        "error.check.tooBig",
        "error.cip.tooComplex",
        "error.cip.digraphTooBig",
        "error.sdf.tooBig",
        "error.descr.tooBig",
        "error.open.tooBig",
        "error.sub.dbSize",
        "error.anal.abundance",
        "error.anal.empty",
        "error.hilite.query",
        "err.mol.draw.tooBig",
        "err.parent.formula",
        "error.chem.scc",
        "error.fukui.mixture",
        "error.fukui.notThreeD",
        "error.fukui.implicitHydrogen",
        "error.fukui.notNeutral",
        "error.fukui.element",
        "error.fukui.bondLength",
        "error.fukui.overlap",
        "error.fukui.nonFinite",
        "error.fukui.severalRecords",
        "error.fukui.protonation",
        "error.fukui.stereo",
        "error.fukui.shape",
        "error.fukui.volume",
    ];
    if CHEM_DATA_KEYS.contains(&key) {
        Some(DATA)
    } else if CHEM_INPUT_KEYS.contains(&key) {
        Some(INPUT)
    } else {
        None
    }
}

/// The exit code of the engine error `key`: the one mapping of keys onto the table (exact keys first, then prefixes). A key that names no
/// class is the engine refusing what the command line asked (a formula, a molecule, a setting it cannot use): usage (2). The errors about
/// the data a command read (nothing overlaps, a run cancelled) are listed as data (1).
pub fn code_of_key(key: &str) -> u8 {
    match key {
        "err.run.integrity" => return INTEGRITY,
        "err.run.input" => return INPUT,
        "err.run.selector" => return SELECTOR,
        "err.run.output" => return OUTPUT,
        "err.run.internal" => return INTERNAL,
        _ => {}
    }
    if key == "err.cli.timeout" {
        TIMEOUT
    } else if key == "err.file.wiffGrowing" || key == "err.pack.growing" {
        GROWING
    } else if INPUT_KEYS.contains(&key)
        || key.starts_with("err.file.")
        || chem_code(key) == Some(INPUT)
    {
        INPUT
    } else if OUTPUT_KEYS.contains(&key) {
        OUTPUT
    } else if SELECTOR_KEYS.contains(&key) {
        SELECTOR
    } else if DATA_KEYS.contains(&key)
        || key.starts_with("error.molecules.")
        || chem_code(key) == Some(DATA)
    {
        DATA
    } else if INTEGRITY_PREFIXES.iter().any(|p| key.starts_with(p)) {
        INTEGRITY
    } else {
        USAGE
    }
}

/// The generic key (`err.run.*`) for a command that failed with `code` and gave no key of its own: it maps back onto the same code.
pub fn generic_key(code: u8) -> &'static str {
    match code {
        INTEGRITY => "err.run.integrity",
        INPUT => "err.run.input",
        SELECTOR => "err.run.selector",
        OUTPUT => "err.run.output",
        INTERNAL => "err.run.internal",
        GROWING => "err.file.wiffGrowing",
        TIMEOUT => "err.cli.timeout",
        USAGE => "err.cli.usage",
        _ => "err.run.data",
    }
}

/// The exit code of `e`.
pub fn code_of(e: &mzlab_core::Error) -> u8 {
    code_of_key(e.key)
}

/// For the tests of usage errors: the code a list of arguments earns, 4 when one names a path that is not there (`/no/such`, `/nonexistent`), else 2.
#[cfg(test)]
pub(crate) fn usage_or_missing(a: &[&str]) -> u8 {
    if a.iter().any(|x| x.starts_with("/no")) {
        INPUT
    } else {
        USAGE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_onto_the_table() {
        assert_eq!(code_of_key("err.file.cutShort"), INPUT);
        assert_eq!(code_of_key("err.sample.unknown"), SELECTOR);
        assert_eq!(code_of_key("err.flow.step.unknown"), SELECTOR);
        assert_eq!(code_of_key("err.flow.param.unknown"), INTEGRITY);
        assert_eq!(code_of_key("err.flow.param.range"), USAGE);
        assert_eq!(code_of_key("err.cli.set"), USAGE);
        assert_eq!(code_of_key("err.cli.file"), INPUT);
        assert_eq!(code_of_key("err.cli.out"), OUTPUT);
        assert_eq!(code_of_key("err.normative.input"), INPUT);
        assert_eq!(code_of_key("err.flow.cancelled"), DATA);
        assert_eq!(code_of_key("err.file.wiffGrowing"), GROWING);
        assert_eq!(code_of_key("err.cli.timeout"), TIMEOUT);
        for c in [
            DATA, USAGE, INTEGRITY, INPUT, SELECTOR, OUTPUT, INTERNAL, GROWING, TIMEOUT,
        ] {
            assert_eq!(code_of_key(generic_key(c)), c);
        }
        assert_eq!(code_of_key("err.flow.compare.few"), USAGE);
        assert_eq!(code_of_key("err.pda.none"), DATA);
        assert_eq!(code_of_key("err.run.internal"), INTERNAL);
        assert_eq!(code_of_key("err.suspects.registry"), INTEGRITY);
        assert_eq!(code_of_key("err.suspects.empty"), INTEGRITY);
        assert_eq!(code_of_key("err.suspects.param"), USAGE);
    }

    #[test]
    fn chemistry_keys_split_syntax_impossible_and_unreadable() {
        for k in [
            "err.formula.unreadable",
            "err.formula.element",
            "err.adduct.unknown",
            "error.graph.smiles",
            "error.grafo.cut.mode",
            "error.sub.query",
        ] {
            assert_eq!(code_of_key(k), USAGE, "{k}");
        }
        for k in [
            "err.formula.mzLow",
            "error.grafo.cut.aromatic",
            "error.hilite.query",
            "error.grafo.cut.bond",
            "err.iso.adductTooMany",
            "err.iso.massLow",
            "error.sub.dbSize",
            "error.grafo.tooBig",
        ] {
            assert_eq!(code_of_key(k), DATA, "{k}");
        }
        for k in [
            "error.label.request",
            "error.grafo.molfile",
            "error.sdf.molfile",
            "error.check.molfile",
            "err.search.request",
            "error.sub.db",
        ] {
            assert_eq!(code_of_key(k), INPUT, "{k}");
        }
    }
}
