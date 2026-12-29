// @ts-check
// Flow (administrator mode): the words of the canvas. Plain names, a line of «why» and a category for every step; the base chain that is always there, the add-on
// analyses (each a short list of steps), the starting templates (lists of add-ons). A step without an entry keeps the title of its descriptor.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;

  /** category → colour variable value (Okabe-Ito), icon of F.icon, and the word shown beside the colour */
  F.CATS = {
    input: { color: "#0072B2", icon: "import", word: "Data in" },
    process: { color: "#009E73", icon: "flow", word: "Process" },
    search: { color: "#E69F00", icon: "search", word: "Match & identify" },
    output: { color: "#56B4E9", icon: "export", word: "Data out" },
  };
  /** @type {Record<string, [string, string, string]>} [plain name, category, why] */
  F.NAMES = {
    "import.raw": ["Import raw files", "input", "Reads the instrument files you chose."],
    "convert.mzml": ["Convert to mzML", "input", "Writes the spectra in an open format other tools can read."],
    "spectra.centroid": ["Centroid spectra", "input", "Turns profile spectra into peaks, file by file; files that are already centroided pass through unchanged."],
    "index.mzidx": ["Import data", "input", "Reads your files once and keeps a fast index."],
    "features.estimate": ["Estimate settings", "process", "Measures the noise and peak width of your files and proposes settings."],
    "features.detect": ["Find features", "process", "Finds the peaks that rise above the noise in each file."],
    "features.align": ["Align samples", "process", "Lines up the same compound across files, correcting small shifts in time."],
    "features.gapfill": ["Fill gaps", "process", "Looks for the signal again where a file missed a compound that others have."],
    "table.filter": ["Keep reliable rows", "process", "Drops rows seen too rarely, too small, or no bigger than the blank."],
    "features.ms2_link": ["Link fragment spectra", "process", "Attaches the fragmentation spectra to the peak they came from."],
    "export.table_csv": ["Save table as CSV", "output", "Writes the feature table to a file you can open in Excel."],
    "spectra.chimeric": ["Check mixed spectra", "process", "Flags fragmentation spectra that contain more than one compound."],
    "formula.ms1": ["Molecular formulas", "search", "Suggests chemical formulas that fit each mass and its isotope pattern."],
    "formula.ms2": ["Formulas from fragments", "search", "Checks the suggested formulas against the fragments that were measured."],
    "spectra.match": ["Match to library", "search", "Compares your fragment spectra with a library of known compounds."],
    "spectra.insilico": ["Predicted fragments", "search", "Predicts how a candidate should break and compares it with the measured spectrum."],
    "rt.predict": ["Check retention time", "search", "Asks whether the time a compound came out is plausible for its structure."],
    "annot.level": ["Confidence level", "search", "Says how sure each identification is, from a guess to a confirmed standard."],
    "screen.suspects": ["Find suspects", "search", "Looks for the compounds of your suspect lists in the feature table, by mass and formula."],
    "annot.regulatory": ["Regulatory lists", "search", "Checks whether a compound is on a list of regulated or suspected substances."],
    "tp.generate": ["Predict transformation products", "search", "Lists the products a parent compound could turn into."],
    "tp.suspects": ["Products as a table", "process", "Writes those products as a feature table to join with the measured one."],
    "tp.filter": ["Filter products", "search", "Keeps the products that show up in your data."],
    "tp.link": ["Link product spectra", "search", "Attaches the fragment spectra to each product."],
    "tp.network": ["Product network", "search", "Links the products that come from each other, with the evidence for each link."],
    "tp.pillars": ["Pillars of the link", "search", "Puts the MS2, the RT shift and the kinetics of each product against the parent, side by side."],
    "tp.chains": ["Polymer products table", "search", "Lists the products of a polymer with their length, ends, reaction and area, and their series."],
    "tp.scheme": ["Transformation scheme", "search", "Draws how the products come from the parent, as a figure and a table."],
    "tp.position": ["Where it changed", "search", "Proposes which part of the molecule was modified."],
    "structure.render": ["Draw the change", "output", "Draws the parent with the modified position marked."],
    "structure.draw": ["Draw a structure", "input", "Lets you draw the parent compound."],
    "structure.reactivity": ["Where it reacts", "search", "Estimates which parts of the parent are most reactive."],
    "structure.moiety": ["Contains moiety", "process", "Keeps the candidates whose structure holds a group you name (or the ones without it)."],
    "spectra.msn_graph": ["Fragmentation graph", "process", "Builds the tree of fragments and neutral losses of one infusion."],
    "msn.library_export": ["Save as library", "output", "Writes the spectra of the tree as a library file."],
    "msn.table_export": ["Save as tables", "output", "Writes the ions and the losses of the graph as CSV tables."],
    "chrom.transitions": ["Transition table", "process", "Integrates each SIM ion or SRM transition of a table in each file, inside its RT window."],
    "features.mrm": ["MRM feature table", "process", "Finds the peaks of every transition the files hold and aligns them: one row per transition and peak."],
    "chrom.uv_peaks": ["Find UV peaks", "process", "Integrates the peaks of the UV trace of each file."],
    "features.table": ["Feature table", "process", "Detects and aligns the features of the files and writes the table."],
    "quant.calibrate": ["Apply calibration curves", "process", "Turns the signal of each compound into a concentration with the curves you imported."],
    "quant.targets": ["Target list", "process", "Integrates every target of a table (m/z and RT window) in every file, one pass per file."],
    "quant.curve": ["Calibration curve", "process", "Fits a weighted line to the integrated peaks of the standards and gives the concentration of every sample, with LOD and LOQ."],
    "quant.kinetics": ["First-order rate", "process", "Divides the areas of a time series by the UV area of a reference peak and fits k, with its interval, for every ion and series."],
    "qc.mass_accuracy": ["Check mass accuracy", "process", "Measures the mass error of each file on known ions and, if you choose a model, corrects the m/z of the feature table."],
    "spectra.ms2": ["Read MS2 spectra", "input", "Reads the MS2 scans of data-dependent runs as spectra."],
    "qc.run_order": ["Check run order", "process", "Counts the QC, blank and standard files of each batch along the injection order and warns about gaps."],
    "quant.semi_estimate": ["Semi-quantitative estimate", "process", "Estimates the concentration of every feature from the standards you measured, with a 90 % interval."],
    "export.fbmn_bundle": ["Export for GNPS (FBMN)", "output", "Writes the quantification table, one MS2 spectrum per feature and the ion identity pairs that GNPS feature-based molecular networking takes."],
    "export.annotations": ["Export annotations", "output", "Writes one CSV with the candidates of every identification method for each feature, with the level and the evidence."],
    "report.methods": ["Methods text", "output", "Writes the methods of a run, with every parameter, from its run record."],
    "table.drift": ["Correct drift", "process", "Brings each batch to the level of the QC files along the injection order."],
    "features.group": ["Group ions", "process", "Groups the rows that are one compound (isotopes, adducts) and keeps every row."],
    "features.companions": ["Find companion ions", "process", "Finds the ions that co-elute with each unit-mass row as isotopes, adducts or in-source fragments, with the evidence of each pair."],
    "features.pair": ["Pair polarities", "process", "Pairs the features of the positive and the negative method by neutral mass and RT, to see which species show in both polarities."],
    "features.union": ["Join series", "process", "Joins the feature tables of several series into one target list, so every cell of the campaign is measured once."],
    "table.kmd": ["Kendrick mass defect", "search", "Lists the series of ions that share the same mass defect."],
    "table.halogen": ["Halogen groups and series", "search", "Finds the rows with a chlorine or bromine pattern and the series that differ by a repeating unit, with the evidence."],
    "table.background": ["Known background ions", "search", "Tags the rows that match a known background ion, with the level and the reason."],
    "table.pca": ["Explore with PCA", "process", "Shows how the samples group along the main components."],
    "table.stats": ["Compare conditions", "process", "Tests each compound between the conditions of the design."],
    "table.compare": ["Compare with the reference", "process", "Puts each signal against the reference and the blank to flag candidate transformation products."],
    "table.kinetic_class": ["Kinetic class", "process", "Gives each signal a class from its time course (bell, rising, decreasing, background) and keeps every row."],
    "table.trend": ["Trend and priority", "process", "Ranks each signal by how clearly it rises or falls over time, how intense it is and how confident its identity is."],
    "table.conditions": ["Present in conditions", "process", "Says in which conditions each signal is present and whether their controls show it too. It needs no times."],
    "tp.dig_lr": ["Dig unit-resolution series", "search", "Scores the possible products of a parent in a series at unit resolution."],
    "table.plausible": ["Check the values", "process", "Runs seven sanity checks on the numbers of the table and reports what looks wrong."],
    "export.inclusion": ["Save inclusion list", "output", "Writes the m/z and time windows of the expected products as a CSV for the next acquisition."],
    "export.mztab": ["Save table as mzTab-M", "output", "Writes the feature table as an mzTab-M file, an open format for sharing results."],
    "tp.review": ["Decide the levels", "search", "Keeps your decision for each row: a level, a note, or not a product."],
    "msn.figure": ["Save graph as figure", "output", "Draws the fragmentation graph as an SVG, an HTML page or a PNG."],
    "meta.compare": ["Compare algorithms", "process", "Runs a step once per variant on the same data and measures how the outputs differ."],
    "spectra.lookup": ["Find library spectra", "search", "Pulls from a library the entries with a given name, accession or precursor m/z."],
    "table.match": ["Match table rows to library", "search", "Compares the fragment spectrum of every table row with a library of known compounds."],
  };
  F.INPUT_NAMES = { raw: "Raw files", mzml: "mzML files", mzidx: "Scan index", spectra: "MS2 spectra", library: "Spectral library", structure: "Parent structure", samples: "Sample list", table: "Feature table" };

  /** what a step can need that no step makes by itself, by F.needKey: in words after «Needs», the title of its card, the files to choose; `made`: the page starts it empty @type {Record<string, {words: string, title?: string, accept?: string, made?: boolean}>} */
  F.NEEDS = {
    library: { words: "a spectral library", title: "Spectral library", accept: ".msp,.mgf,.json,.txt" },
    suspects: { words: "a suspect list", title: "Suspect list", accept: ".mzsus,.csv,.tsv,.txt" },
    lists: { words: "a regulatory list", title: "Regulatory list", accept: ".mzsus" },
    structure: { words: "the parent molecule", title: "Parent structure" },
    design: { words: "a design table", title: "Design table", accept: ".csv,.tsv,.txt,.json" },
    "spectra.insilico.suspects": { words: "candidate structures", title: "Candidate structures", accept: ".csv,.tsv,.txt,.json" },
    "structure.moiety.candidates": { words: "a list of structures", title: "List of structures", accept: ".csv,.tsv,.txt,.json" },
    "rt.predict.standards": { words: "the retention times of known compounds", title: "Known retention times", accept: ".csv" },
    "features.pair.pos": { words: "a table of the positive mode", accept: ".mzfeat" }, "features.pair.neg": { words: "a table of the negative mode", accept: ".mzfeat" },
    "quant.calibrate.curves": { words: "calibration curves", title: "Calibration curves", accept: ".csv" },
    "quant.curve.responses": { words: "the peak areas", title: "Peak areas", accept: ".csv" }, "quant.curve.standards": { words: "a table of standards", title: "Standards", accept: ".csv,.json" },
    "quant.kinetics.areas": { words: "the areas of the targets", title: "Peak areas", accept: ".csv" }, "quant.targets.targets": { words: "a target list", title: "Target list", accept: ".csv,.json" },
    "quant.semi_estimate.standards": { words: "standards with their concentration", title: "Standards", accept: ".csv" }, "report.methods.run": { words: "the record of a run", title: "Run record", accept: ".json" },
    "tp.review.decisions": { words: "your decisions", title: "Decisions", made: true },
  };

  /** the base: always present, configurable, never removable. The first entry is also the node that holds the raw files */
  F.BASE = [
    { key: "import", title: "Import data", why: F.NAMES["index.mzidx"][2], steps: ["spectra.centroid", "index.mzidx"] },
    { key: "table", title: "Build feature table", why: "Finds peaks in every file, aligns them and fills gaps: one row per compound.", steps: ["features.detect", "features.align", "features.gapfill"] },
  ];
  /** the columns of the canvas are the steps of the page, with its words */
  F.COLUMNS = [["files", "flow.step.files"], ["find", "flow.step.find"], ["align", "flow.step.align"], ["identify", "flow.step.identify"], ["export", "flow.step.export"]];
  /** the step of the page a step of the plan belongs to @param {string} id */
  F.stageOf = id => {
    if (/^(spectra\.(centroid|ms2|chimeric)|index\.|import\.|convert\.|chrom\.|features\.(estimate|detect|mrm|table))/.test(id)) return "find";
    if (/^(features\.|table\.(filter|merge|drift))/.test(id)) return "align";
    return F.nameOf(id)[1] === "output" || id.startsWith("export.") ? "export" : "identify";
  };
  /** steps that read the infusion open in Data with no file in the plan: the canvas joins them to the raw files */
  F.INFUSION_STEPS = ["spectra.msn_graph"];
  /** steps with a view: a card beside the step, off until the run made a result of this type (a view is not a step of the plan) */
  F.STEP_VIEWS = { "spectra.msn_graph": { title: "View graph", why: "Opens the fragmentation graph.", result: "report" } };
  /** the analyses a user adds to the base */
  F.ADDONS = [
    { id: "formulas", name: "Molecular formulas", line: "Suggest formulas for each feature.", steps: ["formula.ms1"] },
    { id: "fragformulas", name: "Formulas from fragments", line: "Check formulas against measured fragments.", steps: ["formula.ms1", "formula.ms2"] },
    { id: "chimeric", name: "Check mixed spectra", line: "Flag fragment spectra that contain more than one compound.", steps: ["spectra.chimeric"] },
    { id: "match", name: "Match to a spectral library", line: "Compare fragment spectra with known compounds.", steps: ["table.match"] },
    { id: "insilico", name: "Predicted fragments", line: "Compare a candidate's predicted breakage with the measured spectrum.", steps: ["spectra.insilico"] },
    { id: "rt", name: "Check retention time", line: "Ask whether the time a compound came out is plausible.", steps: ["rt.predict"] },
    { id: "level", name: "Confidence level", line: "Say how sure each identification is.", steps: ["annot.level"] },
    { id: "regulatory", name: "Regulatory lists", line: "Flag regulated and suspected substances.", steps: ["annot.regulatory"] },
    { id: "tp", name: "Transformation products", line: "Predict and look for the products of a parent.", steps: ["tp.generate", "tp.link"] },
    { id: "group", name: "Group ions", line: "Group the isotopes and adducts of each compound, one row per ion.", steps: ["features.group"] },
    { id: "companions", name: "Find companion ions", line: "Find the isotopes, adducts and fragments that rise and fall with a unit-mass ion.", steps: ["features.companions"] },
    { id: "pair", name: "Pair polarities", line: "Match the positive and the negative features of the same species by neutral mass and RT.", steps: ["features.pair"] },
    { id: "union", name: "Join series", line: "Make one target list from the tables of all the series, to measure every file once.", steps: ["features.union"] },
    { id: "reliable", name: "Keep reliable rows", line: "Drop the rows seen too rarely, too small or no bigger than the blank.", steps: ["table.filter"] },
    { id: "network", name: "Product network", line: "Link the products that come from each other.", steps: ["tp.network"] },
    { id: "chains", name: "Polymer products table", line: "List the products of a polymer with their length, ends, reaction and area.", steps: ["tp.chains"] },
    { id: "scheme", name: "Transformation scheme", line: "Draw how the products come from the parent.", steps: ["tp.scheme"] },
    { id: "tpfilter", name: "Filter products", line: "Keep the products that show up in your data.", steps: ["tp.filter"] },
    { id: "position", name: "Where it changed", line: "Propose which part of the molecule was modified.", steps: ["tp.position"] },
    { id: "reactivity", name: "Where it reacts", line: "Estimate which parts of the parent are most reactive.", steps: ["structure.reactivity"] },
  ];
  // `steps`: a plan of its own (no feature-table base), the steps in order, each wired to what fits
  // `presets`: {stepId: preset} written in the plan; `tail`: steps added after the add-ons; `note`: the card carries F.UNIT_NOTE
  // `more`: kept under «More templates» instead of on the first row
  F.TEMPLATES = [
    { id: "tp", name: "Find transformation products", good: "Good for: degradation or metabolism studies.", addons: ["tp"] },
    { id: "table", name: "Feature table", good: "Good for: a first look at your data.", addons: [] },
    { id: "lrtable", name: "Unit-resolution feature table", good: "Good for: full-scan files from a triple quadrupole or an ion trap (unit resolution): a table of nominal-mass candidates, no accurate-mass formulas.", note: true, addons: ["reliable"], presets: { "features.detect": "lr" }, params: { "table.filter": { blank_ratio: 3, dup_da: 0.3 } }, tail: ["features.estimate", "export.table_csv"] },
    { id: "identify", name: "Untargeted analysis", good: "Good for: unknown compounds in real samples, with formulas and library matches.", addons: ["group", "formulas", "match", "level"], params: { "features.align": { mode: "ion" } } },
    { id: "msn", name: "Fragmentation tree of a standard", good: "Good for: an MSn infusion of a known compound: its fragments, neutral losses and sub-formulas, as a library and a table.", help: "Fragmentation rules: CID vs HCD (see the MSn manual).", steps: ["spectra.msn_graph", "msn.library_export", "msn.table_export"], params: { "spectra.msn_graph": { interpret: true } }, addons: [] },
    { id: "bentazone", name: "Bentazone / transformation products", good: "Good for: a parent degraded over time (bentazone or any other), positive or negative, unit or high resolution: the files decide the polarity and the resolution.", addons: ["tp", "tpfilter", "position", "network"], more: true },
    { id: "targeted", name: "Targeted check", good: "Good for: a list of compounds you already suspect.", addons: ["formulas", "match", "level", "regulatory"], more: true },
    { id: "tpseries", name: "TP time series", good: "Good for: how products rise and fall over the minutes of a treatment (needs a sample list with times).", addons: ["tp", "tpfilter", "reliable", "network"], more: true },
    { id: "tpstudy", name: "TP study", good: "Good for: the products of one parent in unit-resolution files with a sample list: the aligned table, a kinetic class per row, the hypotheses and their link, the suspects as a table, the targets with their origin, the kinetics and the three pillars of each link.", note: true, addons: ["tp", "tpfilter"],
      tail: ["table.kinetic_class", "tp.dig_lr", "tp.suspects", "features.union", "quant.targets", "quant.kinetics", "tp.pillars"],
      wire: { "table.kinetic_class": { table: ["features.gapfill.table"], samples: ["file:samples"] }, "tp.suspects": { hypotheses: ["tp.generate.hypotheses"] }, "features.union": { table: ["features.gapfill.table", "tp.suspects.table"] }, "quant.targets": { targets: ["features.union.targets"] }, "quant.kinetics": { areas: ["quant.targets.table"] }, "tp.dig_lr": { table: ["features.gapfill.table"] }, "tp.pillars": { tp: ["tp.link.tp"], samples: ["file:samples"] } },
      params: { "features.detect": { floor: 3000, min_height: 7000, min_sigma: 0 }, "features.gapfill": { floor: 3000 }, "features.union": { origin: "on" }, "quant.targets": { offset: "auto", blank_pattern: "blank*" } }, more: true },
    { id: "standards", name: "Standards check", good: "Good for: checking that the standards and the blanks behave before you trust a table (needs a sample list).", addons: ["reliable"], params: { "table.filter": { qc_cv_max: 30 } }, more: true },
    { id: "blankfree", name: "Blank-corrected table", good: "Good for: a table without what the blanks also show (needs a sample list with blanks).", addons: ["reliable"], params: { "table.filter": { blank_ratio: 3 } }, more: true },
  ];
  /** the honest label of the unit-resolution template: shown in its card and in the issues panel */
  F.UNIT_NOTE = "Unit resolution: m/z values are nominal (± the measured window); a row is a candidate, at most level 4 from MS1 alone (level 3 with an MS2 match, level 1 only with a standard).";
  /** @param {string} id */
  F.nameOf = id => (F.NAMES[id] || [id, "process", ""]);
})();
