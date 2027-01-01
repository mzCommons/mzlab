//! The English text of an engine error for the terminal: the catalogue the page shows (`mzlab/web/lang/en/errors-*.js`) with its `{param}` filled in,
//! and the key kept in brackets so the message can still be searched or matched by scripts. A message that does not start with a known key passes
//! unchanged (usage errors, file-system errors).

use mzlab_core::readers::TRACES_ONLY;

const CATALOG: &str = concat!(
    include_str!("../../../mzlab/web/lang/en/errors-a-m.js"),
    include_str!("../../../mzlab/web/lang/en/errors-file.js"),
    include_str!("../../../mzlab/web/lang/en/errors-flow.js"),
    include_str!("../../../mzlab/web/lang/en/errors-llm.js"),
    include_str!("../../../mzlab/web/lang/en/errors-n-w.js"),
    include_str!("../../../mzlab/web/lang/en/sirius.js"),
);

/// The people's names of the memory phases (`memory.phase.<id>`), the ones the page puts in the same sentence.
const PHASES: &str = include_str!("../../../mzlab/web/lang/en/more-lv-defaults.js");

/// `CATALOG` with the escapes of its JavaScript strings resolved (`\\u201c`, `\\"`), so the terminal shows the characters the page shows.
static PLAIN: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| unescaped(CATALOG));

fn unescaped(js: &str) -> String {
    let mut out = String::with_capacity(js.len());
    let mut rest = js;
    while let Some(i) = rest.find('\\') {
        out += &rest[..i];
        let tail = &rest[i + 1..];
        let code = tail
            .strip_prefix('u')
            .and_then(|t| t.get(..4))
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .and_then(char::from_u32);
        let (c, used) = match (code, tail.chars().next()) {
            (Some(c), _) => (c, 5),
            // a text stays on its line of the catalogue
            (None, Some('n' | 't')) => (' ', 1),
            (None, Some(c)) => (c, c.len_utf8()),
            (None, None) => break,
        };
        out.push(c);
        rest = &tail[used..];
    }
    out + rest
}

/// The text of `key` in a catalogue of one `"key": "text",` per line, its escapes already resolved.
fn text_in(catalog: &'static str, key: &str) -> Option<&'static str> {
    let sign = format!("\n  \"{key}\": \"");
    let da = catalog.find(&sign)? + sign.len();
    let row = catalog[da..].lines().next()?.trim_end();
    let line = row.strip_suffix(',').unwrap_or(row);
    line.strip_suffix('"')
}

/// The catalogue text of `key` (the language of the terminal), `None` when the key has none.
pub(crate) fn catalog_text(key: &str) -> Option<&'static str> {
    text_of(key)
}

/// `partial_read::finish`, then one `hint:` line on stderr for each cause that has a sentence in the catalogue.
pub(crate) fn partial_finish(command: &str, o: &mut crate::Outcome) {
    let seen = crate::partial_read::since(0);
    crate::partial_read::finish(command, o);
    let mut told: Vec<&str> = Vec::new();
    for p in &seen {
        // damaged chromatograms alone: the sentence is about them, not about spectra
        let key = match p.losses.shown_cause() {
            TRACES_ONLY => TRACES_ONLY,
            _ => &p.cause,
        };
        if let Some(text) = key
            .starts_with("warn.")
            .then(|| catalog_text(key))
            .flatten()
            .filter(|t| !t.contains('{') && !told.contains(t))
        {
            o.stderr += &format!("hint: {text}\n");
            told.push(text);
        }
    }
}

fn text_of(key: &str) -> Option<&'static str> {
    text_in(&PLAIN, key)
}

/// The key whose text the terminal shows, the same choice as `I18N.err` in the desktop app: a memory refusal that names its phase has the
/// sentence with the numbers (`error.memoryBudgetFase[.<fase>]`), and a key with a `.native` text uses it (the limit is this computer's memory).
fn returned_key(key: &str, phase: Option<&str>) -> String {
    let base = match phase {
        Some(f) if key == "error.memoryBudget" => {
            let own = format!("error.memoryBudgetFase.{f}");
            if text_of(&own).is_some() {
                own
            } else {
                "error.memoryBudgetFase".to_string()
            }
        }
        _ => key.to_string(),
    };
    let native = format!("{base}.native");
    // only these have a native variant (`err.flow.step.native` is a key of its own): the memory sentences and the browser-only wording
    // ("reload the page", "the browser ran short of space"); the list is the one of `NATIVE` in `mzlab/web/i18n.js`
    const NATIVE_KEYS: &[&str] = &["error.badIndex", "error.generic", "err.engine.indexCrash"];
    if (base.starts_with("error.memory") || NATIVE_KEYS.contains(&base.as_str()))
        && text_of(&native).is_some()
    {
        native
    } else {
        base
    }
}

/// The parameters of `Error`'s `Display` form (` k=v k2=v2`): a word that starts with `name=` opens a parameter, the others continue its value.
pub(crate) fn text_params(remainder: &str) -> Vec<(String, String)> {
    params(remainder)
}

fn params(remainder: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    for word in remainder.split(' ').filter(|p| !p.is_empty()) {
        let name = word
            .split_once('=')
            .map(|(k, _)| k)
            .filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        match (name, v.last_mut()) {
            (Some(k), _) => v.push((k.to_string(), word[k.len() + 1..].to_string())),
            (None, Some((_, val))) => {
                val.push(' ');
                val.push_str(word);
            }
            (None, None) => return Vec::new(),
        }
    }
    v
}

pub(crate) fn human(msg: &str) -> String {
    let (key, remainder) = msg.split_once(' ').unwrap_or((msg, ""));
    if !(key.starts_with("err.") || key.starts_with("error.")) {
        return msg.to_string();
    }
    render(msg, key, remainder)
}

/// A calm notice (the one the desktop app gives its page as `{"key", "params"}`) as the terminal line: «text (key)».
pub fn warning(n: &crate::convert::Notice) -> String {
    // the parameters stay whole (a file name with spaces or `=`), which the text form `key k=v` cannot tell apart
    let par = n
        .params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    render_params(n.key, n.key, par)
}

/// A notice of the engine documents (`warnings` of `file method`) as the terminal line: «text (key)».
pub(crate) fn notice_text(key: &str, params: Vec<(String, String)>) -> String {
    render_params(key, key, params)
}

/// An entry of `method/1.warnings` (key and place) as the Method window says it: «text (key)», or «key: place» for a key without a text.
pub(crate) fn method_note(key: &str, place: &str) -> String {
    match text_of(key) {
        Some(t) => format!("{} ({key})", t.replace("{place}", place)),
        None => format!("{key}: {place}"),
    }
}

/// An engine error as the terminal says it, from its own key and parameters: a value with spaces and `name=` words (a channel id) stays whole,
/// which the text form `key k=v` cannot tell apart.
pub(crate) fn human_error(e: &mzlab_core::Error) -> String {
    let par = e
        .params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    render_params(&e.to_string(), e.key, par)
}

/// The failure of a path that cannot be read: `path` is the path alone, `detail` the text of the operating system.
pub(crate) fn file_error(
    path: impl std::fmt::Display,
    detail: impl std::fmt::Display,
) -> mzlab_core::Error {
    mzlab_core::Error::new("err.cli.file")
        .with("path", path)
        .with("detail", detail)
}

/// The failure of a file that `std::fs` could not read: not found only when it is not there, else the path and the cause (a binary file read
/// as text, a folder, no permission).
pub(crate) fn unread(path: &str, e: &std::io::Error) -> mzlab_core::Error {
    match e.kind() {
        std::io::ErrorKind::NotFound => {
            mzlab_core::Error::new("err.session.fileNotFound").with("name", path)
        }
        std::io::ErrorKind::InvalidData => file_error(path, "not a text file"),
        _ => file_error(path, e),
    }
}

/// An answer of an engine route that has not the shape the command reads: not an index problem, a defect of the command.
pub(crate) fn answer_error(route: &str) -> mzlab_core::Error {
    mzlab_core::Error::new("err.cli.answer").with("route", route)
}

/// The file a job reads, added to a damaged-index error (see `with_file`).
pub(crate) fn with_job_file(
    e: mzlab_core::Error,
    job: &mzlab_core::flow::Job,
) -> mzlab_core::Error {
    // the plan input that drives the job, else the labels of its first input port
    let file = job.item_name.clone().unwrap_or_else(|| {
        let first = job.inputs.first().map(|(_, a)| a.as_slice());
        let names = first.unwrap_or_default().iter();
        names
            .filter_map(|x| x.label.as_deref())
            .collect::<Vec<_>>()
            .join(", ")
    });
    with_file(e, &file)
}

/// The error of one file of several, with `file` added unless it names its file already: the text of a reader says what is wrong, not where.
pub(crate) fn of_file(e: mzlab_core::Error, file: impl std::fmt::Display) -> mzlab_core::Error {
    let named = |k: &str| ["file", "name", "path"].contains(&k);
    if e.params.iter().any(|(k, _)| named(k)) {
        return e;
    }
    e.with("file", file)
}

/// A damaged index names the file the caller was reading; the engine does not know it. Other errors and an error that has a `file` pass unchanged.
fn with_file(e: mzlab_core::Error, file: &str) -> mzlab_core::Error {
    if e.key != "error.badIndex" || file.is_empty() || e.params.iter().any(|(k, _)| *k == "file") {
        return e;
    }
    e.with("file", file)
}

/// The next call for a key whose failure has one fixed answer; the commands that know more (the file, the step) set their own hint.
pub(crate) fn default_hint(key: &str) -> &'static str {
    match key {
        "err.cli.file" => "check that the path exists and can be read; a relative path starts at the current folder",
        "err.channel.unknown" => "list the channel ids of the file with `mzlab-cli file channels FILE --json`",
        "err.raw.ms2.precursor" => "list the precursors of the file with `mzlab-cli raw ms2 list FILE`",
        "err.flow.report.duplicateFile" => "give each file a unique name in both samples and the attribution table",
        "err.flow.report.unknown" => "use a report id from the registry returned with an empty reports object",
        "err.flow.report.setting" => "remove the unknown setting or use one of the listed names",
        "err.flow.followUp.missing" => "give the flow-reports/1 of a request that selects follow_up, or the request itself",
        "err.flow.followUp.action" => "use the id of an action in `ranked` of the follow-up report: only a recommended action has a list",
        "err.flow.followUp.ms2" => "choose an action of kind ms2: the other actions have no targets to isolate",
        "err.flow.screen.csv" => "add the missing column to the header: name, InChIKey or SMILES, formula or mass (optional rt, fragments)",
        "err.ms2links.table" => "give the ms2links/1 that `flow run` wrote with features.ms2_link for this same table",
        "err.pillars.table" => "give the pillars/1 that `flow run` wrote with tp.pillars for this same table",
        "err.lipid.standards" => "correct the line it names: `mzlab-cli quant lipids --help` lists the columns",
        "err.semi.table" => "give the CSV that `mzlab-cli quant semi` (or the step quant.semi_estimate) wrote for this same table",
        "err.card.decisions" => "give the feature-decisions/1 of this row: `mzlab-cli schema feature-decisions/1` shows its keys",
        "err.card.uv" => "give the feature-uv/1 that `mzlab-cli table uv --id N --out uv.json` wrote for this same row",
        "error.badMzfeat" => "give a .mzfeat table of a run (`mzlab-cli flow tables RUNDIR` lists them); a CSV of the table is not one",
        "err.cli.answer" => "this is a bug of mzlab-cli: report the command line, no data is needed",
        "error.badIndex" => "delete the .mzidx named in `file` and run the same command again: it builds the index anew (or `mzlab-cli file index FILE --cache DIR`, which keeps it for the next calls)",
        k if OFFER_KEYS.contains(&k) => OFFER_HINT,
        _ => "",
    }
}

/// Files of a layout, version or scan type mzLab does not read yet: a shared file is how the reader learns it. The same public form
/// and the same keys as the site's «Donate this file» link (DIAG.OFFER_KEYS, diagnosi.js; tests/test_issue_forms.py); the user attaches the file or pastes a link there, and it becomes public (docs/users/send-files.md).
const OFFER_KEYS: [&str; 26] = [
    "err.file.wiff",
    "err.file.wiffScanType",
    "err.file.wiffPeriods",
    "err.file.wiffMassRange",
    "err.file.recordVariant",
    "err.file.folderDamaged",
    "err.file.rawVersion",
    "err.file.rawDamaged",
    "err.file.brukerDamaged",
    "err.file.uimfDamaged",
    "err.file.mbiDamaged",
    "err.file.tofwerkDamaged",
    "err.file.t2dDamaged",
    "err.file.lecoDamaged",
    "err.file.uepDamaged",
    "err.file.uepChannels",
    "err.file.xmsDamaged",
    "err.file.iontofDamaged",
    "err.file.isodatDamaged",
    "err.file.iarcDamaged",
    "err.file.elementDamaged",
    "err.file.exchangeDamaged",
    "err.file.shimadzu",
    "err.file.traces",
    "err.file.notAccepted",
    "err.load.failed",
];
const OFFER_HINT: &str = "if the file is complete, mzLab does not read this layout yet: if you may share the file, offer it at https://github.com/mzCommons/mzlab/issues/new?template=file-offer.yml (attach the file, zipped, or paste a download link: it becomes public under CC0; terms in docs/users/send-files.md)";

/// The page and the app open a `.zip` themselves; the commands read the files it holds.
const ZIP_HINT: &str = "unzip it first: `mzlab-cli file unzip FILE.zip --out FOLDER` writes the mass-spectrometry files it holds; then give those files";
/// Files of everyday programs: refused like any other, but nobody should be asked to publish them.
const NOT_MS: [&str; 23] = [
    "jpg", "jpeg", "png", "gif", "svg", "tif", "tiff", "pdf", "doc", "docx", "xls", "xlsx", "ods",
    "ppt", "pptx", "txt", "md", "csv", "tsv", "json", "html", "mp4", "py",
];

/// Whether the file an error names can be instrument data worth offering: true unless its extension belongs to an everyday program.
fn may_be_ms_data(e: &mzlab_core::Error) -> bool {
    let name = e.params.iter().find(|(k, _)| *k == "name");
    let ext = name.and_then(|(_, n)| n.rsplit_once('.')).map(|(_, x)| x);
    e.key != "err.file.notAccepted"
        || !ext.is_some_and(|x| NOT_MS.contains(&x.to_ascii_lowercase().as_str()))
}

impl crate::Outcome {
    /// An engine error as a failure: the code of its key (`exit::code_of`), its text rendered from the error itself (`human_error`)
    /// and its key and parameters for `error/1`.
    pub(crate) fn fail_error(e: &mzlab_core::Error) -> Self {
        let has = |key: &str, end: &str| {
            let mut p = e.params.iter();
            p.any(|(k, v)| *k == key && v.to_ascii_lowercase().ends_with(end))
        };
        let zip = e.key == "err.file.notAccepted" && has("name", ".zip")
            || e.key == "err.file.renamed" && has("kind", "zip");
        let hint = match default_hint(e.key) {
            _ if zip => ZIP_HINT,
            OFFER_HINT if !may_be_ms_data(e) => "",
            h => h,
        };
        Self::fail_plain(e).with_hint(hint)
    }

    fn fail_plain(e: &mzlab_core::Error) -> Self {
        crate::Outcome {
            code: crate::exit::code_of(e),
            stdout: Vec::new(),
            stderr: format!("error: {}\n", human_error(e)),
            error: Some(Box::new(crate::Failure {
                key: e.key.to_string(),
                params: e
                    .params
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
                ..crate::Failure::default()
            })),
        }
    }
}

/// `msg` with its leading error key rendered: «text (key, unused=params)».
fn render(msg: &str, key: &str, remainder: &str) -> String {
    render_params(msg, key, params(remainder))
}

fn render_params(msg: &str, key: &str, par: Vec<(String, String)>) -> String {
    let phase = par
        .iter()
        .find(|(k, _)| k == "fase")
        .map(|(_, v)| v.as_str());
    let Some(text) = text_of(&returned_key(key, phase)) else {
        return msg.to_string();
    };
    let mut t = text.to_string();
    let mut rest = String::new();
    // the header of a refused file is for `--json` and the page: a line has no room for it
    for (k, v) in par.into_iter().filter(|(k, _)| k != "head") {
        let sign = format!("{{{k}}}");
        if t.contains(&sign) {
            let name = (k == "fase")
                .then(|| text_in(PHASES, &format!("memory.phase.{v}")))
                .flatten();
            t = t.replace(&sign, name.unwrap_or(&v));
        } else {
            rest += &format!(", {k}={v}");
        }
    }
    format!("{t} ({key}{rest})")
}

/// A usage, input or selector failure (codes 2, 4, 5) ends with the help of the command that was run: `(mzlab-cli file channels --help)`, not another's.
pub(crate) fn with_help(args: &[String], mut o: crate::Outcome) -> crate::Outcome {
    if !matches!(o.code, 2 | 4 | 5)
        || !o.stderr.starts_with("error: ")
        || o.stderr.contains("--help)")
    {
        return o;
    }
    if o.stderr.starts_with("error: unknown command") {
        o.stderr += "(mzlab-cli --help)\n";
        return o;
    }
    let command = match crate::cmd::find(args) {
        Some((e, _)) => format!("{} ", e.name),
        None => match args.first() {
            Some(_) => crate::cmd::group_of(args).map_or(String::new(), |(p, _)| format!("{p} ")),
            None => String::new(),
        },
    };
    o.stderr += &format!("(mzlab-cli {command}--help)\n");
    o
}

/// What `main` answers when the program panics (the release profile aborts, so a hook answers before the abort): the failure `err.run.internal`,
/// exit 1, one `error/1` on stdout under `--json`. A command should refuse bad input with 2 or 4 before it gets here; this is the net under a bug.
pub fn panic_outcome(args: &[String], detail: &str) -> crate::Outcome {
    let detail: String = detail.chars().take(300).collect();
    let o = crate::Outcome::fail_error(
        &mzlab_core::Error::new("err.run.internal").with("detail", detail),
    )
    .with_hint("this is a bug of mzlab-cli: report the command line, no data is needed");
    let command = crate::cmd::find(args).map_or("", |(e, _)| e.name);
    with_help(args, crate::contract::finish(args, command, o))
}

/// The answer to an argument that is not valid UTF-8 (`args` holds it lossily, `at` is its index): exit 2 and, under `--json`, one `error/1`.
pub fn not_utf8_outcome(args: &[String], at: usize) -> crate::Outcome {
    let o = crate::Outcome::fail_error(&mzlab_core::Error::new("err.cli.usage").with(
        "message",
        format!(
            "argument {} is not valid UTF-8 (shown as {:?}): rename the file or pass a path made of UTF-8 text",
            at + 1,
            args[at]
        ),
    ));
    with_help(args, crate::contract::finish(args, "", o))
}

#[path = "stdout.rs"]
mod stdout;
pub use stdout::write_stdout;

#[cfg(test)]
#[path = "error_text_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "no_panic_tests.rs"]
mod no_panic_tests;

#[cfg(test)]
#[path = "error_next_step_tests.rs"]
mod next_step_tests;

// The `--params` file of `features` and `peak table --auto`: an empty or blank file is a usage error (exit 2), almost always a failed redirect.

/// `Err` (a usage error) naming `path` when `text` holds nothing but white space.
pub fn refuse_blank(path: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!(
            "{path}: the params file is empty (a failed redirect?); write a JSON object, or {{}} for the defaults"
        ));
    }
    Ok(())
}

/// The same check for a file not read yet; a file that cannot be read is left to the reader's own error.
pub fn refuse_blank_path(path: &std::path::Path) -> Result<(), String> {
    match std::fs::read_to_string(path) {
        Ok(t) => refuse_blank(&path.display().to_string(), &t),
        Err(_) => Ok(()),
    }
}

/// A `--params PATH` value read as a path; a file that is empty or blank is refused here, at parse time.
pub fn params_path(p: String) -> Result<std::path::PathBuf, String> {
    let p = std::path::PathBuf::from(p);
    refuse_blank_path(&p)?;
    Ok(p)
}
