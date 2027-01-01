//! The rows of `RELATED` (`related.rs` holds the type): task words, `see_also` and bulk equivalents, one row per command or Flow step. Kept apart so
//! that adding a row never lengthens a function of `related.rs` for the size guard.

use super::related::{r, Rel};

const LR_BULK: &str = "mzlab-cli quant targets FILE... --targets T.csv: every m/z + RT window of a list in every full-scan file, area and S/N, one call; SIM/SRM channels: peak table FILE... --auto";
const PEAK_BULK: &str = "mzlab-cli peak table FILE... --auto: every peak of every channel of every file in one call; a target list: step chrom.transitions";

pub(crate) static RELATED: &[Rel] = &[
    r("mcp", "claude desktop cowork assistant mcp model context protocol server stdio without a shell connect claude code add register config paste", &["flow check", "flow steps"])
        .ex("mzlab-cli mcp --config code --root FOLDER"),
    r("serve", "serve the site locally on this computer offline page browser localhost loopback server windows 7 old pc usb stick without the app", &["mcp"])
        .ex("mzlab-cli serve SITE_FOLDER --open"),
    r("--version", "version commit build release dev cite citation provenance which build is this how to cite a dev build", &["commands"])
        .ex("mzlab-cli --version --json"),
    r("file figure", "export plot chart vector scene PDF PowerPoint slide pixels DPI print", &["spectrum export", "trace chrom"])
        .ex("mzlab-cli file figure scene.json --format pdf --out figure.pdf --json"),
    r("file list", "inventory folder directory what is there", &["file inventory", "file info", "sample list"]),
    r("file inventory", "inventory samples checksum", &["file list", "sample list"]),
    r("file info", "inventory what kind experiment sim mrm full scan", &["file channels", "file list", "file method"]),
    r("raw info", "profile centroid label ion counting quantum grid nominal stepped mass offset what kind of data tic total ion current at once without index", &["file info", "raw cache", "trace xic"]),
    r("raw cache", "index cache build check prebuild entries", &["file index", "raw info"]),
    r("raw log", "instrument log status log trailer pressure trace pump pressure spray voltage capillary temperature injection time agc over the run tune diagnostics series of a raw thermo", &["file method", "raw info", "trace chrom"]),
    r("raw events", "events warnings errors error log messages of the instrument what went wrong during the run acquisition aborted stopped spray unstable run start end", &["raw log", "file method", "raw info"]),
    r("raw masscal", "lock mass calibration check background contaminant ions mass accuracy error ppm offset spread drift is the mass axis calibrated", &["qc.mass_accuracy", "raw info", "raw xic"]),
    r("raw xic", "is this real peak or noise blip verdict state offset calibrate mz-offset peak trace nothing detected forced absent present at this mass time many ions counted counts poisson detection limit upper limit carryover verdict cps ions factor dwell fill time scan type read from the method of the file min_half max_fwhm max_asym half height width symmetry", &["quant targets", "trace xic", "raw info"])
        .bulk("mzlab-cli raw xic FILE... --mz M1,M2,... --rt A,B: every mass in every file, one call; a list with an RT window per row: quant targets"),
    r("raw scan", "spectrum mean window background subtracted what is in the spectrum here that is not in the background ions masses bins net unknown contaminant interference ratio", &["raw xic", "spectrum get", "raw info"]),
    r("raw ms2", "ms2 msms product ion epi precursors fragmented list per precursor one precursor only product spectrum neutral loss water nh3 co co2 product xic does the fragment follow the parent correlation tandem which scans contain this fragment diagnostic product ion find spectra that lose a neutral mass precursor purity chimeric co-isolated isotope pattern fit of a formula", &["spectrum get", "raw xic", "spectrum compare"])
        .ex("mzlab-cli raw ms2 spectrum run.mzML --precursor 229.1 --rt 6.5,7.5"),
    r("raw where", "where is this mass which sample has this m/z in the open files apex retention time intensity scans above the noise fragmented ms2 count found nowhere not found locate an ion in every file", &["raw xic", "raw ms2", "trace xic"])
        .ex("mzlab-cli raw where a.mzML b.mzML --mz 305.1234 --ppm 5"),
    r("raw mdf", "mass defect filter filtered chromatogram fractional mass pfas halogenated surfactant homologue kendrick defect window tic of peaks with a mass defect between freestyle mass defect filter", &["raw xic", "raw where", "raw scan"])
        .ex("mzlab-cli raw mdf run.mzML --md 0.90-0.99 --mz 200,800"),
    r("raw isotopes", "isotope pattern ratio m+1 m+2 carbon count formula check counting error sigma z score chlorine bromine sulfur interference coelution agrees with the formula 13c spill over spillover instrument channel plus one bin large molecule figure picture plot svg draw traces by eye", &["ion pattern", "raw xic", "raw scan"]),
    r("raw companions", "companion ions rise and fall with this mass coelute correlated adduct sodium ammonium potassium dimer in-source loss fragment water neutral loss mass difference table relation which other masses follow", &["features.companions", "raw isotopes", "raw scan"]),
    r("raw profile", "time course kinetics formation curve rise decay carryover wash rinse intermediate rise fall shape trend series over time spearman sporadic flat absent each series samples.json figure picture plot svg by eye", &["raw xic", "sample table", "quant.kinetics"]),
    r("file method", "method acquisition parameters collision energy spread ces declustering potential dp fill time q1 resolution precursor tandem msms ms2 name mismatch wrong label lc gradient dad source", &["file items", "file info", "sample list"])
        .ex("mzlab-cli file method run.wiff --sample 1"),
    r("file sequence", "thermo xcalibur sequence sld run list vials injection volume sample id comment instrument method processing method raw file names data folder which files an injection list holds order of a batch", &["file info", "file method", "file list"])
        .ex("mzlab-cli file sequence run.sld --json"),
    r("file functions", "waters function lock mass lockspray reference scans read as ms2 mse high energy wrong reading correct change set by user", &["file items", "file channels", "flow auto"])
        .ex("mzlab-cli file functions run.mzML --function 2=ms2"),
    r("file channels", "sim srm mrm channel list transitions", &["trace chrom", "peak table"]),
    r("file convert", "convert mzml vendor wiff raw sample names apply dad uv pda detector delay at conversion move uv onto ms clock", &["sample list", "sample select", "file validate", "convert.mzml", "dad delay"])
        .ex("mzlab-cli file convert run.wiff --out mzml/ --json"),
    r("file mzpeak", "write mzpeak parquet zip archive open format hupo psi draft successor of mzml smaller faster to read from python export convert", &["file convert", "file validate", "file info"])
        .ex("mzlab-cli file mzpeak run.mzML --out mzpeak/ --json"),
    r("file mgf", "write mgf mascot generic format ms/ms ms2 peak list msconvert gnps sirius export convert whole run", &["file convert", "spectrum export", "spectra.ms2"])
        .ex("mzlab-cli file mgf run.mzML --out mgf/ --json"),
    r("file mzml", "rewrite repair fix mzml index indexed indexedmzml checksum truncated cut damaged broken duplicate id obsolete cv term names update reindex", &["file validate", "file convert", "file info"])
        .ex("mzlab-cli file mzml old.mzML --out fixed/ --json"),
    r("sample list", "sample names wiff", &["sample select", "file convert", "file method"]),
    r("sample table", "roles blank qc standard control dark time point names which file is which identify role of each file samples.json tp.dig_lr tp.link not recognised lab words naming", &["sample import", "sample pair", "sample design propose", "tp.dig_lr"]),
    r("sample import", "metadata csv tsv sample names roles group blank dark wash qc standard from a spreadsheet unmatched duplicate samples.json tp.dig_lr", &["sample table", "sample pair", "tp.dig_lr"]),
    r("sample pair", "roles of a table check preview which files left out proposed from the name dark control standard samples.json tp.dig_lr tp.link tp.network pairing tp-pairing notes of the link", &["sample table", "sample import", "tp.dig_lr"]),
    r("sample check", "experimental design conflicts before a run different instrument method polarity units m/z range controls missing compare files", &["sample table", "sample pair", "sample design validate"]),
    r("features", "non-targeted untargeted feature table csv peak picking all files many shift offset calibrate calibration correct mz-offset per-polarity polarity positive negative duplicate rows near duplicates same peak twice products lost nominal resolution triple quadrupole qtrap profile preset", &["features.table", "features.gapfill", "features.detect", "estimate", "flow run"])
        .ex("mzlab-cli features a.mzML b.mzML --report report.json --out table.csv"),
    r("estimate", "estimate parameters from the data noise floor minimum height threshold snr fwhm peak width rt tolerance mz tolerance ppm da mass defect background level measured values set lines before a run nominal resolution preset hint does my data need it rt drift between files retention time warp dead time dead volume void centwave level per mass band noisy low mass region optimize optimise try variants grid trials best score", &["flow defaults", "features", "flow run"]),
    r("llm context", "assistant ai propose candidate structures smiles for one feature card structure task check the model answer proposals actor agent", &["table card", "mol check"]),
    r("llm params", "rule proposals plan parameters folder of files rule confidence signals measured estimate quoted next to the proposal set lines apply to a plan emit-set", &["estimate", "flow defaults", "flow check", "flow recipe"]),
    r("quant.targets", "target list every file integrate area snr state detected forced absent weak noise signals controls matrix false positives threshold shape gate half height width symmetry min_half max_fwhm max_asym ions per target ion counts cps to ions factor of each file poisson snr in ions dwell fill time scan type", &["quant targets", "features.union", "quant.curve"]),
    r("quant carryover", "carryover carry-over memory effect ghost peak wash after a loaded sample injection order sequence previous injection percent", &["quant targets", "peak table", "sample table"]),
    r("quant dia", "peptide proteomics dia swath data independent spectral library fasta decoy fdr interference label free diann openswath spectronaut windows", &["search peptides", "quant proteins", "quant peptides"]),
    r("quant peptides", "peptide proteomics srm mrm prm panel transitions light heavy labelled sil aqua internal standard ratio calibration curve targeted skyline transition list", &["ion peptide", "quant targets", "quant ion-ratio"]),
    r("quant proteins", "proteomics protein groups inference parsimony shared peptides label-free lfq maxlfq abundance dda shotgun tmt itraq silac isobaric tag reporter ion heavy labelled channels bridge fasta fdr mzidentml mzid mztab maxquant replicates ratio", &["search peptides", "quant peptides", "ion peptide"]).ex("mzlab-cli quant proteins a.raw b.raw --fasta human.fasta.gz --mztab study.mztab --out study.json"),
    r("quant union", "one target list for many series conditions replicates polarities join merge feature tables campaign across series contaminant flag before acquisition", &["quant targets", "features"]),
    r("quant targets", "target list several samples of one wiff file choose samples sample ids per sample column windows many files batches internal standard reference rt drift shift align retention time correction mass offset shift per polarity negative positive calibration error many targets every file one call area snr integrate loop thousands of calls full scan low resolution xic table state detected forced absent weak noise signals controls matrix false positives threshold shape gate half height width symmetry min_half max_fwhm max_asym ions per target ion counts cps to ions factor of each file poisson snr in ions dwell fill time scan type", &["trace xic", "quant union", "raw xic", "peak table", "dad delay"])
        .ex("mzlab-cli quant targets --targets T.csv A.mzML B.mzML --blank-pattern 'blank*' --min-sn 5 --set min_half=3 --rt-ref auto --log log.json"),
    r("table mobility", "ccs collision cross section column feature table every row ion mobility tims timstof 1/k0 all features csv with ccs --isomers split isomers separate mobility peaks", &["trace mobility", "ion ccs", "table row"]).ex("mzlab-cli table mobility series.mzfeat run1.d run2.d --set z=1 --format csv"),
    r("lib edit", "msp library editor curate clean fix repair correct metadata precursor adduct duplicates merge filter in-house spectra peak order validate", &["lib find", "spectrum export", "spectrum match"]).ex("mzlab-cli lib edit mylab.msp --fix --duplicates --out clean.msp"),
    r("table spectra", "ms2 spectra of every row feature table export mgf gnps2 gnps fbmn molecular networking sirius ms file msms consensus", &["table attrib", "spectrum export", "table row"]).ex("mzlab-cli table spectra series.mzfeat --index idx --format sirius --out series.ms"),
    r("trace mobility", "ion mobility ims tims timstof pasef 1/k0 inverse reduced mobility drift time mobilogram map isomers same mass separated by mobility heatmap frame ramp waters hdmse synapt cyclic agilent 6560", &["trace xic", "spectrum get", "file info"]).ex("mzlab-cli trace mobility run.d --mz 364.12 --ppm 15 --rt 5.1,5.4"),
    r("trace tic-ion", "which ion makes this tic peak rise total ion current peak ion not the base peak background hover shade", &["trace xic", "spectrum get", "peak candidates"]).ex("mzlab-cli trace tic-ion run.mzML --rt 4.2,7.8"),
    r("trace image", "maldi desi mass spectrometry imaging msi ion image picture map of an m/z over the pixels tissue section spatial distribution imzml fleximaging raster heatmap where transition mrm", &["trace xic", "spectrum get", "file info"]).ex("mzlab-cli trace image section.imzML --mz 734.5 --ppm 10 --norm tic"),
    r("dad purity", "uv peak purity co-elution hidden compound shoulder impure peak spectra across the peak similarity angle threshold dad pda diode array", &["dad peaks", "dad spectrum", "dad delay"]).ex("mzlab-cli dad purity f.wiff --rt 4.1,4.6"),
    r("dad delay", "delay lag detector pda uv dad ms offset flow cell tubing synchronise align uv to ms time shift correction", &["dad peaks", "dad ms-at", "file convert"]),
    r("table check", "check handwritten assignments CSV formula SMILES measured ion adduct tolerance fragments duplicates retention time", &["ion mz", "mol find"])
        .ex("mzlab-cli table check assignments.csv --json"),
    r("table compare", "blank reference ratio subtraction candidate products background contaminant carryover matrix blank", &["table.filter", "tp.dig_lr"]),
    r("table pfas", "pfas perfluoroalkyl polyfluoroalkyl fluorinated mass defect per carbon md/c kendrick diagnostic fragments cf3 c2f5 neutral losses cf2 ladder ms2 evidence candidate formula fluorine", &["table compare", "spectrum get"]),
    r("table diff", "diff what changed between two tables differences parameter change sets versions gained lost split merged moved regrouped kept rows area change recipe values differ", &["table compare", "features.align"]),
    r("table row", "one feature row of the table detail page xic of every file ms1 ms2 identity cells quality row/2 id charts of rows in one file for a phone traces file beside the table phone viewer mztraces row_traces_set/1 all", &["table compare", "spectrum get", "file index"])
        .ex("mzlab-cli table row t.mzfeat --id 3 --traces --index idx/"),
    r("table kinetics", "kinetics one feature over time area height replicates mean sd condition normalised absent na kin-series/1 id", &["table slots", "quant.kinetics"])
        .ex("mzlab-cli table kinetics t.mzfeat --id 3"),
    r("table products", "transformation products table tp metabolites degradation list time of the maximum over the half life of the parent tmax ratio series median still rising kinship groups/1", &["tp.link", "tp.pillars", "quant.kinetics", "table kinetics"])
        .ex("mzlab-cli table products t.mzfeat --samples samples.json"),
    r("table evidence", "evidence of one row in one record product table library match formula control time course in-source agree disagree shortlist which rows to look at first left out reason put back row-evidence/1", &["table products", "table row", "table.match"])
        .ex("mzlab-cli table evidence t.mzfeat --shortlist --candidates hits.json"),
    r("table qc", "quality control of a feature table qc report carryover previous injection filled gaps pooled qc replicates cv injection order sample roles qc/2", &["table.drift", "peak qc", "quant carryover"])
        .ex("mzlab-cli table qc t.mzfeat --samples samples.json"),
    r("campaign decide", "banco bench 2b decision save feature_decisions.csv level identity justification who decided actor user auto agent assistant refused history decision-saved/1", &["table slots"]),
    r("features.ms2_link", "attach ms2 to rows dda dedicated ms2 files separate injection precursor rt window provenance sha-256 scans collision energy apex nitrogen rule parity manual link unlink decisions ms2links/1", &["spectrum link", "table slots"]),
    r("spectrum link", "link unlink ms2 by hand manual decision wrong row move ms2 to another row decisions file ms2links/1 actor user", &["features.ms2_link"])
        .ex("mzlab-cli spectrum link dec.json --unlink --row 12 --file a.mzML --precursor 268.1 --out dec2.json"),
    r("table slots", "feature view slots one row what is missing structure xic kinetics ms2 isotopes uv sim filled empty fill step source feature-slots/1 id linked ms2 links of the row ms2links/1 links file link to parent pillars/1", &["table row", "dad spectrum", "features.ms2_link", "tp.pillars"])
        .ex("mzlab-cli table slots t.mzfeat --id 3 --links ms2links.json"),
    r("table card", "export feature card one html page per feature svg charts print pdf report provenance sha-256 citation xic kinetics ms2 feature-card/1 decided level note decision structure drawing on the parent accepted structure smiles the chemist accepted from the assistant proposals feature-decisions/1 uv-vis slot uv spectrum lambda max on the card feature-uv/1", &["table slots", "table row", "table uv"])
        .ex("mzlab-cli table card t.mzfeat --id 3 --index idx --out card.html"),
    r("table uv", "uv vis spectrum at the apex lambda max difference reference run t0 co-elution window delay dad", &["table slots", "dad spectrum", "dad delay", "table card"])
        .ex("mzlab-cli table uv t.mzfeat --id 3 --pda s.wiff --blank b.wiff"),
    r("trace xic", "extracted ion chromatogram eic xic many ions many masses list of ions every mass every m/z sweep range grid step from to scan masses loop tens of thousands of calls mz mass offset shift calibrate calibration wrong error mz-offset auto internal reference standard rt drift retention time shift align traces of files polarity per-polarity positive negative scans ion counts per point ions column cps to ions fill time dwell time", &["peak table", "trace chrom", "chrom.transitions", "raw xic", "quant targets", "peak noise"])
        .bulk("one call per file: --mz M1,M2,... (or --sweep) gives every ion; never one call per ion")
        .ex("mzlab-cli trace xic s.mzML --mz 364.4,194.2 --da 0.3 --out xic.json"),
    r("peak candidates", "is this a real peak or a spike noise lone point support contiguous scans half height s/n local baseline gap xic lens", &["peak noise", "peak auto", "trace xic"]),
    r("peak noise", "noise of an ion counting trace floor of one ion poisson s/n check ion scale cps to ions", &["trace xic", "raw xic", "peak table"]),
    r("peak alkanes", "retention index ri kovats van den dool kratz linear temperature programmed n-alkane series alkane standard mix c8 c40 ladder gc-ms ei library search index column", &["peak table", "spectrum match"])
        .ex("mzlab-cli peak alkanes alkanes.qgd --out series.json"),
    r("peak qc", "qa/qc quality control internal standard control ion along a series rt drift area cv qc replicates ppm check the sequence", &["peak table", "raw masscal", "quant targets"])
        .ex("mzlab-cli peak qc blank.mzML s1.mzML qc1.mzML --mz 364.4 --rt 14.3 --ppm 5 --ratio"),
    r("trace chrom", "chromatogram channel tic bpc sim srm trace csv whole trace every point cap thinned points dropped", &["file channels", "peak table", "trace xic"]).bulk(PEAK_BULK),
    r("peak auto-lr", "integrate peaks one trace sim mrm area snr state detected absent shape gate", &["quant targets", "peak table", "chrom.transitions"]).bulk(LR_BULK),
    r("peak auto", "integrate peaks one trace high resolution click guard refused force evidence s/n", &["features", "features.detect", "peak auto-lr"])
        .bulk("mzlab-cli features FILE... --out table.csv: every high-resolution peak of many files in one call (peak table --auto is the low-resolution engine)"),
    r("peak edges", "click on a trace nearest apex window junk refused guard force points s/n manual", &["peak area", "peak auto-lr", "peak table"]),
    r("peak area", "integrate one peak area", &["peak table"])
        .bulk("mzlab-cli peak table FILE... --windows PATH: the same fixed windows in every trace of every file, one call"),
    r("peak table", "integrate integration quantify area snr every peak all traces channels many files batch sim srm mrm xic target windows state forced detected versus integrated absent column area height noise in ions poisson s/n ion counts cps to ions ion scale scan type fill time dwell time full scan file ems epi q1 read from the scans of the file one call per file fixed windows internal reference rt drift move windows retention time shift", &["chrom.transitions", "peak auto-lr", "trace xic", "quant.curve"])
        .ex("mzlab-cli peak table a.mzML b.mzML --auto --out peaks.json"),
    r("spectrum get", "mass spectrum scan deconvolve charge state multiply charged neutral mass isotope clusters blank subtract minus background spectrum before after the peak two windows residue wrong bin sum add scans window ms2 epi product ion counts ions credible enough fill time nominal mass bin bins binning rebin unit resolution profile split fragment integer offset centre of mass peak apex fwhm background sides high resolution orbitrap ppm", &["spectrum list", "raw xic", "spectra.centroid"])
        .ex("mzlab-cli spectrum get f.mzML --rt 6,7 --ms-level 2 --sum"),
    r("spectrum compare", "compare two ms2 spectra cosine similarity match sample against standard reference library fragments matched ions explained unmatched collision energy same ce product ion spectrum identity confirm calibration", &["spectrum get", "spectrum list", "spectra.match"]).ex("mzlab-cli spectrum compare sample.mzML std.mzML --a-rt 6.2 --b-rt 6.3 --a-precursor 253.1"),
    r("spectrum residual", "subtract reference ms2 spectrum minus standard what is left unexplained remainder residual mixture chimeric co-eluting two compounds parent product transformation shifted fragments scale explained shared left search the remainder", &["spectrum compare", "spectrum get", "spectra.match"]).ex("mzlab-cli spectrum residual mix.mzML std.mzML --a-rt 6.2 --b-rt 6.3"),
    r("spectrum injections", "flow injection fia injection plug detect find replicate injections no column background stream carrier", &["spectrum ions", "spectrum get", "file info"]).ex("mzlab-cli spectrum injections fia.mzML"),
    r("spectrum ions", "direct infusion syringe flow injection nanospray fia table of ions one row per ion mean spectrum no chromatography rsd stability share of scans charge isotopes", &["spectrum get", "ion match", "features"]).ex("mzlab-cli spectrum ions infusion.mzML --min-rel 1 --format csv"),
    r("spectrum header", "scan info header metadata cvparam userparam trailer noise reaction isolation collision energy scaninfo", &["spectrum get", "spectrum list", "raw info"]).ex("mzlab-cli spectrum header run.raw --scan 1"),
    r("sirius status", "sirius csi fingerid open running logged in api account port ready", &["sirius send"]),
    r("sirius send", "send a spectrum a peak a feature to sirius csi fingerid canopus structure formula search import .ms open program", &["sirius status", "spectrum export", "table attrib"]),
    r("ion pattern", "isotope pattern chlorine bromine", &["features.group", "ion mz"]),
    r("ion simulate", "isotope simulation replace centroids profile adducts charge series", &["ion pattern", "ion fit"]),
    r("ion fit", "isotope pattern fit spectrum measured observed theoretical difference stick m+1 m+2 chlorine bromine confirm formula score unit high resolution excel xlsx figure svg batch many formulas times", &["ion pattern", "spectrum get", "raw isotopes"]).ex("mzlab-cli spectrum get f.mzML --rt 6,7 | mzlab-cli ion fit - --set 'formula=C10H12Cl2N2O,adduct=[M+H]+'"),
    r("ion peptide", "peptide proteomics proforma amino acid sequence modification phosphorylation oxidation carbamidomethyl mass charge b y c z ions fragment ladder etd hcd theoretical spectrum site isotope", &["ion pattern", "spectrum get", "ion match"]).ex("mzlab-cli ion peptide 'SAGT[Phospho]EK/2' --set loss=1 --format csv"),
    r("search peptides", "peptide search proteomics fasta protein database identify identification dda shotgun bottom-up trypsin digest digestion decoy false discovery rate fdr q-value psm phosphorylation site localization uniprot", &["ion peptide", "spectrum list", "file convert"]).ex("mzlab-cli search peptides run.raw --fasta human.fasta.gz --set 'variable=Oxidation@M;Phospho@S,T,Y' --out found.json"),
    r("search glyco", "glycopeptide n-glycopeptide glycoproteomics glycoprotein glycosylation n-linked site sequon glycan composition oxonium y ion hcd ethcd fasta decoy fdr q-value localization", &["search peptides", "ion glycan", "spectrum list"]).ex("mzlab-cli search glyco run.raw --fasta human.fasta.gz --glycans human --out glyco.json"),
    r("ion formula", "elemental composition molecular formula candidates exact mass high resolution raw spectrum centroid noise cut isotope fit", &["ion pattern", "raw isotopes"]),
    r("ion glycan", "glycan oligosaccharide monosaccharide sugar composition candidates hexose sialic acid fucose oxonium marker ions permethylated wurcs", &["ion formula", "ms2 annotate"]),
    r("ion match", "adduct neutral loss contaminant", &["features.group", "features.companions", "ion mz"]),
    r("msn graph", "fragmentation tree fragment graph neutral loss infusion", &["msn rules", "ion match"]),
    r("msn tree", "precursor acquisition paths scan counts infusion", &["spectrum list", "msn graph"]),
    r("search", "what is this number search box formula ion jump feature id name of the lists palette compatible", &["ion match", "ion mz", "ion pattern"])
        .ex("mzlab-cli search 18.0106 --set res=hr"),
    r("mol draw", "draw depict structure picture image figure svg png cdxml ket molfile smiles inchi 2d", &["structure.render", "tp.network", "mol export"])
        .ex("mzlab-cli mol draw 'smiles:CCO' --format svg --out ethanol.svg"),
    r("mol parent", "parent compound card formula mass adducts isotope pattern logp pka prediction reference ms2 smiles molfile inchi", &["mol draw", "ion mz", "mol measure"]),
    r("mol parent-ms2", "reference ms2 scan check verify parent card spectrum exists missing sha256 hash peaks product ion vendor raw wiff agilent", &["mol parent", "spectrum get"]),
    r("mol product", "transformation product structure elucidation position site of hydroxylation substitution where is the change isomers candidates smiles probability zone ms2 fragments low resolution triple quadrupole", &["tp.position", "mol frag-atoms", "tp.generate"])
        .ex("mzlab-cli mol product request.json --out structures.json"),
    r("mol biot", "biotransformer metabolites metabolism prediction input file output file csv import export imported hypotheses enzyme reaction provenance", &["tp.generate", "mol parent", "mol link"])
        .ex("mzlab-cli mol biot 'smiles:CCO' --out parent.csv"),
    r("flow record", "provenance record reproducible replay a run rerun repeat reproduce the same run again", &["flow verify", "flow command", "flow report"]),
    r("flow verify", "provenance check fingerprints reproducible digest identical runs replay a run again same outputs", &["flow record", "flow command"]),
    r("flow bp4nta", "bp4nta study reporting tool srt nta reporting sheet checklist journal methods paper supporting information pfas confidence level charbonnet schymanski scale", &["flow record", "table pfas"]),
    r("flow import", "import external feature table of another program mzmine ms-dial msdial mztab gnps gnps2 fbmn quant alignment network into flow package loss report external id", &["flow open", "table long", "flow save"])
        .ex("mzlab-cli flow import quant.csv spectra.mgf --polarity positive --out result.flowpkg --dry-run"),
    r("flow archive", "archive zip keep store long term thesis paper publication deposit bundle package results readable without mzlab manifest sha256 hashes mztab", &["flow record", "flow verify", "file pack"])
        .ex("mzlab-cli flow archive run --in data --out run.zip"),
    r("flow report", "provenance report parameters times", &["flow record"]),
    r("flow run", "stop after a time limit max runtime MZLAB_MAX_RUNTIME maximum time deadline timeout long batch exit 9 resume rerun from the cache", &["flow check", "flow command", "flow steps"]),
    r("flow steps", "plan template step parameters", &["flow recipe", "flow defaults", "flow check", "flow run"]),
    r("flow recipe", "make a plan worked plan example recipe whole campaign template kinetic tp study start from", &["flow steps", "flow check", "flow run", "llm params"]),
    r("flow missing", "why is an expected compound missing not found absent ion no signal noise floor filtered not a product", &["flow tables", "table row", "flow run"]),
    r("flow signals", "signals peaks found in one file while the run goes on detected features strongest largest area mzfeatf signals/1", &["flow tables", "flow run"])
        .ex("mzlab-cli flow signals det-a.mzfeatf --top 50"),
    r("flow results", "download export the results table of a run compounds csv excel xlsx every file area height filter mz rt area ms2 products like mzmine", &["flow tables", "flow report", "table attrib"])
        .ex("mzlab-cli flow results run --tp-only --out products.xlsx"),
    r("flow preview", "preview before start parent peak height per time total signal per file new gone signals map changes between two files replicates differs flowpreview/1", &["flow signals", "trace xic"])
        .ex("mzlab-cli flow preview changes t30.mzML t0.mzML"),
    r("flow command", "replay a run rerun script repeat the run again shell", &["flow record", "flow verify", "flow run"]),
    r("flow defaults", "default parameter value limit unit set key off when empty what can i change", &["flow steps", "flow check", "estimate"]),
    r("commands", "find search help catalog task", &["schema", "flow steps"]),
    r("chrom.transitions", "sim srm mrm target list targeted integrate quantify snr state detected absent channels triple quadrupole many files batch shape bad_shape blip min_half max_fwhm max_asym", &["peak table", "quant.curve", "trace xic"]),
    r("table.filter", "blank subtraction subtract threshold background ions remove drop ions also in the blank sample carryover contaminant matrix blank ratio filter qc cv replicate", &["table compare", "features.align"]),
    r("features.group", "correlated correlation ions isotopes adducts in-source fragments group compound neutral mass", &["ion pattern", "ion match", "features.align"]),
    r("features.companions", "companions companion co-eluting coeluting adducts in-source fragments isotopes m+1 m+2 group isotope group spill-over spillover q1 unit mass nominal low resolution edges", &["features.group", "ion match", "features.align"]),
    r("table.halogen", "halogen halogenated feature table rows chlorine bromine cl br chloro bromo m+2 m+4 isotope pattern homologous series homolog ch2 cf2 pfas perfluoro polyfluorinated repeating unit methylene difluoromethylene peg ethoxylate polyester lactic acid pet oligomers polymer", &["table.kmd", "features.group", "ion pattern"]),
    r("features.union", "union join series conditions replicates one target list all targets many masses every ion many files campaign align rt map suspects polarity contaminant", &["quant union", "quant.targets", "features.align"]),
    r("table pair", "polarity pair positive negative both polarities acid acids amphoteric neutral mass [m+h]+ [m-h]- adduct match rt tolerance two methods feature tables rt map two gradients dead time", &["features.pair", "table polpair", "quant union", "features"]),
    r("table parent-msn", "parent msn spectra infusion files ms3 ms2 collision energy fragmentation spectrum fragments precursor tree parentmsn", &["table row", "mol parent-ms2"]),
    r("table polpair", "polarity proof same neutral mass esi+ esi- both polarities other polarity same course trend pearson tp card high resolution [m+h]+ [m-h]- [m+cl]-", &["table pair", "table row"]),
    r("features.pair", "polarity pair positive negative both polarities acid acids amphoteric neutral mass [m+h]+ [m-h]- adduct match rt tolerance two methods feature tables rt map two gradients dead time", &["table pair", "features.union", "features.align"]),
    r("features.align", "align table samples families ions rt drift retention shift internal reference rt_ref feature table mz tolerance instrument preset orbitrap 5 ppm unit 0.5 da side lobes fourier artefacts drop_artefacts", &["features.group", "features.gapfill"]),
    r("features.detect", "products lost below the height one ion split in two rows nominal resolution triple quadrupole qtrap profile preset floor grid instrument named orbitrap unit", &["features", "features.align"]).ex("mzlab-cli flow run plan.json --in files/ --out out/ --set detect.preset=nominal"),
    r("features.gapfill", "duplicate rows split peak shoulder broad top parent peak same peak two rows merge dedup near duplicates overlap unit resolution", &["features", "features.align"])
        .ex("mzlab-cli flow run plan.json --in files/ --out out/ --set gapfill1.dedup_overlap=0"),
    r("spectra.centroid", "centroid profile peak picking spectra", &["convert.mzml", "spectrum get"]),
    r("tp.dig_lr", "kinetics kinetic series time course dig degradation transformation products parent unit low resolution one ion noise floor roles dark control standard samples.json shape gates min_half max_fwhm max_asym", &["sample table", "sample pair", "sample import", "tp.generate", "table compare"])
        .bulk("one run digs the whole series: every file in index, one table; other settings: rerun in the same --out with --set (cached)"),
    r("tp.generate", "hypotheses transformation products candidates suspects parent formula filter reachable steps m+2 ratio observed isotopes record raw isotopes generations rule file cap study template recipe saved plan tp-study biotransformer imported list provenance", &["tp.dig_lr", "tp.filter", "tp.network", "mol biot"]),
    r("tp.network", "pathway network products draw", &["tp.scheme", "mol draw", "structure.render"]),
    r("tp.pillars", "three pillars link parent product evidence ms2 cosine shared fragments neutral losses rt shift direction earlier later polar kinetics rises parent decays tmax half life supports against", &["tp.link", "table.kinetic_class", "tp.network", "table slots"]),
    r("tp.scheme", "transformation scheme pathway figure svg table arcs reactions products generation steps from the parent paper", &["tp.network", "tp.link", "annot.level", "structure.render"]),
    r("table.trend", "trend priority rank prioritise rising falling flat increase decrease over time ordered samples before after treatment fold change log2 spearman monotonic slope fit points intensity identification level score weights", &["table.kinetic_class", "table compare", "annot.level"]),
    r("table.conditions", "conditions treated control untreated dark blank only in treated present absent presence without times groups compare acid base oxidation stress material additive exclusive", &["table.compare", "table.trend", "table.filter"]),
    r("table.covariate", "compare features with an experimental variable covariate pH catalyst loading temperature irradiance concentration correlation spearman independent reactors replicates metadata", &["table.trend", "table.compare", "sample import"]),
    r("table.removal", "removal percentage adsorption dark light irradiation photocatalysis reactor degradation C0 Cads phase", &["table.compare", "sample removal", "sample import"]),
    r("structure.render", "draw modification structure product", &["mol draw", "tp.network"]),
    r("export.table_csv", "export table csv na not measured cell state excel xlsx spreadsheet sheet semicolon qc rsd", &["export.mztab", "features"]),
    r("mol find", "compound name synonym formula mass look up built-in catalogue list pesticide herbicide fungicide insecticide pharmaceutical contaminant is this compound in the list m/z of a compound my own compounds user added lab list saved molecules origin level", &["mol search", "ion mz", "mol label"]),
    r("quant.curve", "calibration curve quantification lod loq accepted states", &["quant.calibrate", "peak table", "chrom.transitions"]),
    r("quant.kinetics", "rate constant k first order half life decay kinetics time series degradation photolysis injection check uv reference normalise t0 fixed rt windows formation decay product rises then falls consecutive k2 parent k1 products time of the maximum over the half life tmax ratio still rising", &["quant.targets", "chrom.uv_peaks", "quant.curve"]),
    r("quant.competition", "competition kinetics probe compound rate constant second order radical scavenging rate matrix dissolved organic matter initial rate saturation curve rmax half saturation blank sample difference hplc uv times areas", &["quant.kinetics", "quant.targets"]),
];
