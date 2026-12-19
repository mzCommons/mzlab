//! `mzlab-cli peak table FILE... --windows PATH [--sums] [--out PATH]`: the table of the integrations drawn by hand in the Data view
//! (`mzlab_core::manint`), one row per window grouped by channel. Each file gives the `/api/mrm` transitions the engine gives the page (an mzML read as
//! it is, a vendor file through the chromatograms of `readers_mzml::guscio`, as the site reads it), so the CSV is the bytes of the page's export. A
//! `.wiff` gives one sample per sample of the file, named as the site names its mzML (`conversione.js::wiffName`).

use std::fs::File;
use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::fileroutes::mrm_transitions;
use mzlab_core::json::Out;
use mzlab_core::manint::windows_doc;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::Limits;

#[path = "manual_table_ions.rs"]
mod ions_cmd;
#[path = "manual_table_meta.rs"]
mod meta;
#[path = "manual_table_one.rs"]
mod one;
#[path = "manual_table_rtref.rs"]
mod rt;
use crate::{error_text::params_path, Outcome};
use ions_cmd::IonAsk;
use one::csv_to_json;

/// The help text; the column lists come from the constants that write the CSV header, so the help cannot drift from the bytes.
pub fn help() -> String {
    use mzlab_core::manint::{EXT_HEAD, FIG_HEAD, HEAD, QUALITY_HEAD, SN_HEAD, STATE_HEAD};
    let head = HEAD.trim_end();
    let ext = EXT_HEAD.trim_start_matches(',');
    let list = |h: &str| h.trim_start_matches(',').to_string();
    format!(
"mzlab-cli peak table: the integrations drawn by hand on transition / SIM traces, measured again from the files, as CSV.

usage: mzlab-cli peak table (FILE... | --traces PATH...) --windows PATH [--sums] [--times PATH] [--roles PATH] [--columns sn,fig,quality,state,engine,auto,ionratio] [--max-shift MIN] [--rt-ref MZ@RT[:S]] [--background SPEC] [--ions [--scan-type K] [--set NAME=VALUE,...]] [--json] [--out PATH]
       mzlab-cli peak table (FILE... | --traces PATH...) --shifts --windows PATH [--max-shift MIN]
       mzlab-cli peak table (FILE... | --traces PATH...) --auto [--params PATH]

  FILE        an mzML, or a vendor file the app reads (a .wiff with its .wiff.scan gives one sample per sample of the file), in the order of the page
  --windows PATH  a JSON list of windows [{{\"file\": I, \"tr\": J, \"a\": MIN, \"b\": MIN, \"baseline\": \"zero\"|\"edges\"|\"line\", \"line\": [t0, y0, t1, y1], \"label\": NAME,
                  \"follow\": true, \"names\": {{\"I\": NAME}}}}], or the object {{\"windows\": [...]}} that --auto writes (--columns and --max-shift go into it); no window = error:
                  I = the sample (from 0, in the order above), J = its transition in the list of the file, a and b the edges in min,
                  NAME the name given to the window (at most 40 characters, optional). follow: apply the window to the same channel of every
                  other sample that has no window of its own on it (the apex is searched within the window's width on each side; an apex
                  outside the window moves it, no peak leaves it: column origin = manual|applied|shifted|no_peak|too_far; last columns shape,
                  shape_points: peak vs source correlation 0..1, apexes aligned, empty under 5 points); names: a name for one sample alone,
                  by its place I; \"max_shift\": MIN on a window is its own --max-shift
                  \"noise\": [a, b] names the noise stretch of a window; \"noise_scope\": \"file\" keeps it on the window's own sample (a sample that follows the window does not measure it)
  --max-shift MIN  a followed window never moves more than MIN minutes (0 = rigid: windows never move): when the apex found in another sample is farther
              from the source's apex, the window stays where it was, its origin is too_far, and shift_min holds the shift that was refused; MIN is in
              retention time units (min); without it a window follows its apex wherever it is
  --rt-ref MZ@RT[:S]  an internal RT reference: in each sample the channel nearest m/z MZ (within 0.5 Da: a SIM ion, a transition by its Q1, an XIC of --traces)
              gives the shift = its tallest apex within RT +- S (0.6) minus RT, and every window of that sample moves by it (edges, line, noise, splits; a follow
              window reaches each other sample moved by the two shifts' difference, so shift_min is only the rest). weak, edge, ambiguous or
              not_found move nothing (warning). Last column rt_shift_min; --json adds
              rt_ref (per sample: sample_id, file, channel, match_da, rt_shift_min and the evidence of trace xic --rt-ref); one stderr line per sample
  --sums      after the windows of each channel a row sum with the sum of their areas
  --roles PATH    a JSON object {{\"<sample>\": ROLE}} (std, calibration, sample, blank, qc, ...) that replaces the role a sample's name carries; --columns ionratio judges against the std and calibration ones
  --times PATH    a JSON object {{\"<sample>\": MINUTES or null}} that replaces the time point a sample's name carries (null = none); the others keep theirs
  --shifts    instead of the table, where the FIRST window lands in the other samples, as JSON
              [{{\"file\", \"tr\", \"a\", \"b\", \"shift\", \"found_shift\", \"origin\", \"shape\", \"shape_points\"}}] (the bytes of the page's api/manfollow);
              found_shift = the shift the apex search found (null without a peak), also when --max-shift refused it (shift 0, origin too_far)
  --auto      instead of the table, every peak of every channel of every sample found by the engine and grouped by time, as JSON
              {{\"schema\": \"peak-windows/1\", \"windows\", \"log\", \"groups\", \"unmatched\"}} (the bytes of the page's api/manauto); no windows file is needed
  --with-table  with --auto: one answer, the same keys plus \"schema\": \"peak-table-auto/1\" and \"table\" (the --json table of those windows, --columns state by default)
  --params PATH   with --auto: a JSON file {{\"rt_tol_min\", \"half\", \"valley\", \"sn\", \"min_pts\", \"despike\", \"split\", \"min_half\", \"max_fwhm\", \"max_asym\"}}; a missing key keeps its default (shape gates as in peak auto-lr, 0 = off: a window that misses one is state forced, flag bad_shape, with shape_checks)
  --traces PATH   instead of FILEs: a JSON list [{{\"name\", \"conc\"?, \"conc_unit\"?, \"transitions\": [{{\"rt\": [MIN], \"y\": [..], \"panel\"?, \"label\"?, \"unit\"?, \"q1\"?, \"q3\"?, \"name\"?}}]}}] of
                  traces you supply (a chromatogram, an XIC, a DAD trace), or the trace-set/1 or trace/1 that trace xic and trace chrom write, one sample per file:
                  --traces a.json --traces b.json (one channel per trace, an XIC by its m/z); \"corr\" on a window is a note kept in its row. With a panel on a trace the
                  table has more columns after origin: {ext}
  --columns LIST  more columns after the others, any of: state ({state}: forced for a window given or moved by you, detected for the engine's own peak, absent for no_peak), sn ({sn}: the height over the noise of the stretch a window names with \"noise\": [a, b], empty without), engine (area_pos = the area of `peak auto-lr`, the part above the window's line; sn_engine = its sn, the engine's S/N an --auto window carries; `area` here is signed = its area_signed, `snr` is peak1d's own S/N; --json adds definitions); a window with area < 0 is state forced with flag negative_area,
                  noise (noise_scans = usable scans of the noise region, noise_sd = SD about its fitted line, noise_flag = few_scans, constant, nonfinite, spike, gaps; empty without a region; no area reads it), fig ({fig}, on the window's own baseline), quality ({quality}), auto (auto_area, auto_start_min, auto_end_min, auto_diff_pct, auto_state: what peak auto-lr finds in the window, numbers from \"auto_params\" of the windows file, the keys of --params; --json adds auto_summary); the bytes of the page's table
  --background SPEC  the background correction of the Data view on every trace before integrating, logged on stderr: {bg}
  --ions      the ion scale, after every other column: area_ions, height_ions, noise_ions (the noise of the trace at one ion = 1 / the factor), sn_ions (Poisson S/N,
              the floor of one ion), ions_per_cps (the seconds one point accumulates ions), ion_source (method = a method value, data = 1 / the ion quantum of the
              trace, trace = the factor a trace of `trace xic --ions` brought) and ion_scan_type; the cps columns are unchanged and the sum row leaves them empty.
              The scan type of a full-scan file is read from its scans, with the factor `trace xic --ions` gives (ion_source = trace), of SIM / MRM channels it is sim, of a `trace xic --ions` trace the one it carries; --scan-type ems|epi|q1|sim|other names it. The method values are
              --set fill_ms=, dwell_ms=, scan_s=, step_da=, mass_lo=, mass_hi= (repeated or separated by commas); a --set value wins over the dwell read from the method of
              the file. Each sample logs its scan type on stderr; with --json the answer gains `ion_scale` (the same per sample). --scan-type and --set need --ions (exit 2)
  --json      the table as JSON {{\"columns\": [NAME], \"rows\": [{{NAME: TEXT}}]}} (every cell the text of the CSV, so a number keeps its digits); with --shifts or --auto the
              answer is JSON already and --json changes nothing
  --out PATH  write there instead of the standard output

Columns, in this order: {head}.
sample_id = the place of the sample in the order of the files (from 0, counting every sample, also an empty one: the I of a window's \"file\"), file = the file name of
the sample as the engine was given it (Sample.mzML), shift_min = for a followed window the shift (min) its apex search found against the source's apex (empty otherwise).
channel = m/z of a SIM ion, q1>q3 of a transition, ion N without Q1; time_min = the time point of the sample in minutes, read from its name
(t0, 3h, 1 h 30, 90 s; none for a blank or when ambiguous), empty when unknown; label = the name of the window; area in counts x s; snr = peak1d around
the window. Rows grouped by channel, then by sample. Areas and heights in scientific notation with a decimal point (7.84077E+04), read as numbers by a
spreadsheet in any locale.",
        head = head,
        ext = ext,
        bg = mzlab_core::trace_fondo_spec::GRAMMAR,
        sn = list(SN_HEAD),
        fig = list(FIG_HEAD),
        quality = list(QUALITY_HEAD),
        state = list(STATE_HEAD)
    )
}

struct Request {
    files: Vec<PathBuf>,
    windows: PathBuf,
    sums: bool,
    times: Option<PathBuf>,
    roles: Option<PathBuf>,
    shifts: bool,
    auto: Option<PathBuf>,
    with_table: bool,
    traces: Vec<PathBuf>,
    background: Option<mzlab_core::trace_fondo::Fondo>,
    columns: Vec<String>,
    max_shift: Option<f64>,
    rt_ref: Option<mzlab_core::rtref::Spec>,
    ions: Option<IonAsk>,
    json: bool,
    out: Option<PathBuf>,
}

fn minutes(v: &str) -> std::result::Result<f64, String> {
    let ok = |m: &f64| m.is_finite() && *m >= 0.0;
    v.parse::<f64>()
        .ok()
        .filter(ok)
        .ok_or_else(|| "--max-shift needs a number of minutes, 0 or more".into())
}

fn parse(args: Vec<String>) -> std::result::Result<Option<Request>, String> {
    let (mut files, mut windows, mut sums, mut shifts, mut out) =
        (Vec::new(), None, false, false, None);
    let (mut auto, mut params, mut times, mut traces) = (false, None, None, Vec::new());
    let mut roles = None;
    let (mut columns, mut json): (Vec<String>, bool) = (Vec::new(), false);
    let mut max_shift: Option<f64> = None;
    let mut rt_ref = None;
    let (mut background, mut with_table) = (None, false);
    let (mut with_ions, mut scan_type, mut sets): (bool, Option<String>, Vec<String>) =
        (false, None, Vec::new());
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => json = true,
            "--out" => out = Some(PathBuf::from(it.next().ok_or("--out needs a path")?)),
            "--windows" => {
                windows = Some(PathBuf::from(it.next().ok_or("--windows needs a path")?))
            }
            "--params" => params = Some(params_path(it.next().ok_or("--params needs a path")?)?),
            "--times" => times = Some(PathBuf::from(it.next().ok_or("--times needs a path")?)),
            "--roles" => roles = Some(PathBuf::from(it.next().ok_or("--roles needs a path")?)),
            "--traces" => traces.push(PathBuf::from(it.next().ok_or("--traces needs a path")?)),
            "--columns" => {
                let l = it.next().ok_or("--columns needs a list")?;
                if l.is_empty() {
                    return Err("--columns needs a list".into());
                }
                columns = l.split(',').map(str::to_string).collect();
            }
            "--max-shift" => {
                max_shift = Some(minutes(
                    &it.next().ok_or("--max-shift needs a number of minutes")?,
                )?)
            }
            "--rt-ref" => rt_ref = Some(rt::flag(&it.next().ok_or("--rt-ref needs MZ@RT[:S]")?)?),
            "--background" => background = Some(crate::plain::background_flag::parse(&mut it)?),
            "--ions" => with_ions = true,
            "--scan-type" => scan_type = Some(it.next().ok_or("--scan-type needs a kind")?),
            "--set" => sets.push(it.next().ok_or("--set needs NAME=VALUE")?),
            "--sums" => sums = true,
            "--shifts" => shifts = true,
            "--auto" => auto = true,
            "--with-table" => with_table = true,
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => files.push(PathBuf::from(a)),
        }
    }
    if !auto && (with_table || params.is_some()) {
        return Err("--params PATH and --with-table go with --auto".into());
    }
    let ions = ions_cmd::parse_flags(with_ions, scan_type.as_deref(), &sets, !(auto || shifts))?;
    let windows = match (windows, auto) {
        (Some(w), _) => w,
        (None, true) => PathBuf::new(),
        (None, false) => return Err("peak table needs --windows PATH".into()),
    };
    Request {
        files,
        windows,
        sums,
        times,
        roles,
        shifts,
        auto: auto.then(|| params.unwrap_or_default()),
        with_table,
        traces,
        background,
        columns,
        max_shift,
        rt_ref,
        ions,
        json,
        out,
    }
    .checked()
    .map(Some)
}

impl Request {
    /// The flags that cannot go together.
    fn checked(self) -> std::result::Result<Request, String> {
        let auto = self.auto.is_some();
        if self.files.is_empty() == self.traces.is_empty() {
            return Err(
                "peak table needs at least one file, or --traces PATH... (not both)".into(),
            );
        }
        if self.max_shift.is_some() && auto {
            return Err(
                "--max-shift goes with --windows (a window with follow), not --auto".into(),
            );
        }
        if self.rt_ref.is_some() && auto {
            return Err("--rt-ref moves the windows of --windows, not --auto".into());
        }
        if auto && self.shifts {
            return Err("--auto and --shifts are two answers: pick one".into());
        }
        Ok(self)
    }
}

fn io(e: std::io::Error) -> Error {
    Error::new("err.file.index").with("detail", e)
}

/// Whether `given` is the reader's name of a lone sample without a DATA name: «<file> #<number>» (`wiff::nomi`), the extension as the file has it.
fn lone_placeholder(stem: &str, given: &str) -> bool {
    given
        .strip_prefix(stem)
        .and_then(|r| {
            r.get(..5)
                .filter(|e| e.eq_ignore_ascii_case(".wiff"))
                .and(r.get(5..))
        })
        .and_then(|r| r.strip_prefix(" #"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The name of the mzML the site makes for a sample (named `given` by the reader) of the `.wiff` `stem`: `conversione.js::wiffName` with `freeMzml`.
fn wiff_name(stem: &str, given: &str, taken: &[String]) -> String {
    let named = !lone_placeholder(stem, given);
    let clean: String = if named {
        given
            .trim()
            .chars()
            .map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c })
            .take(120)
            .collect()
    } else {
        String::new()
    };
    let base = if clean.is_empty() {
        stem.to_string()
    } else {
        clean
    };
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if free(&format!("{base}.mzML")) {
        return format!("{base}.mzML");
    }
    (1..)
        .map(|i| {
            if i == 1 {
                format!("{base}.wiff.mzML")
            } else {
                format!("{base}_{i}.wiff.mzML")
            }
        })
        .find(|n| free(n))
        .unwrap_or_default()
}

/// One sample read from a file: its name, its `/api/mrm` transitions and, when the ion scale was asked, the `method/1` of the sample.
type Read = (String, String, Option<ions_cmd::Read>);

/// (name, `/api/mrm` transitions) of every sample of the file `p`; a sample whose records lie past the end of its file (a copy cut short) adds a line
/// to `warn`, the table keeps what was read before the cut.
fn samples_of(
    p: &Path,
    taken: &mut Vec<String>,
    warn: &mut String,
    ions: Option<&IonAsk>,
) -> Result<Vec<Read>> {
    let name = p
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let lower = name.to_lowercase();
    if lower.ends_with(".mzml") {
        let f = File::open(p).map_err(io)?;
        let size = f.metadata().map_err(io)?.len();
        let mut m = Mzml::new(f, size);
        let chroms = m.chromatograms(0)?;
        taken.push(name.clone());
        let tr = mrm_transitions(&mut m, &chroms)?;
        let read = ions.map(|a| ions_cmd::read(a, p, None, &mut m, &chroms, &name, warn));
        return Ok(vec![(name, tr, read)]);
    }
    let mut l = mzlab_lettori::open(crate::flow_set::file_set(p)?, &Limits::desktop())?;
    let stem = name
        .rsplit_once('.')
        .map_or(name.as_str(), |s| s.0)
        .to_string();
    let wiff = lower.ends_with(".wiff");
    let list: Vec<(u32, String)> = l.samples().iter().map(|c| (c.id, c.name.clone())).collect();
    let mut out = Vec::new();
    for (c, (id, given)) in list.iter().enumerate() {
        let shell = mzlab_core::readers_mzml::guscio(l.as_mut(), c)?;
        let size = shell.len() as u64;
        let mut m = Mzml::new(shell, size);
        let chroms = m.chromatograms(0)?;
        let n = if wiff {
            wiff_name(&stem, given, taken)
        } else {
            format!("{stem}.mzML")
        };
        let missing = l.missing(c);
        if missing > 0 {
            *warn += &format!("warning: {n}: {missing} records past the end of the file (cut short?): only the points before the cut are integrated\n");
        }
        taken.push(n.clone());
        let tr = mrm_transitions(&mut m, &chroms)?;
        let read = ions.map(|a| ions_cmd::read(a, p, Some(*id), &mut m, &chroms, &n, warn));
        out.push((n, tr, read));
    }
    Ok(out)
}

/// The `files` of `manint` (`[{"name", "transitions"}]`) for the files given, in order; the time point is the engine's, from each name.
pub(crate) fn files_json(files: &[PathBuf], warn: &mut String) -> Result<String> {
    Ok(files_json_timed(files, warn, (None, None), None)?.0)
}

/// `files_json` with the time points of `times` (`{"<sample>": minutes | null}`, the sample as the table writes it) in place of the ones of the names.
fn files_json_timed(
    files: &[PathBuf],
    warn: &mut String,
    meta: meta::Meta,
    ions: Option<&IonAsk>,
) -> Result<(String, Vec<ions_cmd::Scale>)> {
    let mut taken = Vec::new();
    let mut scales = Vec::new();
    let mut o = Out::default();
    o.raw("[");
    let mut first = true;
    for p in files {
        for (name, tr, read) in samples_of(p, &mut taken, warn, ions)? {
            if let (Some(a), Some(r)) = (ions, &read) {
                scales.push(ions_cmd::of_file(a, r, &name));
            }
            o.raw(if first { "{\"name\":" } else { ",{\"name\":" })
                .str(&name);
            meta::put(&mut o, &name, meta);
            o.raw(",\"transitions\":").raw(&tr).raw("}");
            first = false;
        }
    }
    o.raw("]");
    Ok((o.0, scales))
}

fn table(c: &Request, warn: &mut String) -> Result<String> {
    let (times, roles) = (meta::read(&c.times)?, meta::read(&c.roles)?);
    // traces the caller supplies (a chromatogram, an XIC, a DAD trace), as the page sends them or as `trace xic` writes them
    let (files, scales) = if c.traces.is_empty() {
        files_json_timed(
            &c.files,
            warn,
            (times.as_ref(), roles.as_ref()),
            c.ions.as_ref(),
        )?
    } else {
        (
            crate::traces_in::read(&c.traces)?,
            ions_cmd::of_trace_files(c.ions.as_ref(), &c.traces)?,
        )
    };
    let files = crate::plain::background_flag::correct(files, c.background.as_ref(), warn)?;
    if let Some(p) = &c.auto {
        let params = if p.as_os_str().is_empty() {
            String::new()
        } else {
            std::fs::read_to_string(p).map_err(io)?
        };
        let found = mzlab_core::manint::auto_text(&files, &params)?;
        return if c.with_table {
            one::with_table(&files, &found, &c.columns)
        } else {
            Ok(found)
        };
    }
    let text = std::fs::read_to_string(&c.windows).map_err(io)?;
    let name = c.windows.display().to_string();
    // the reference moves the windows of each sample before anything reads them
    let (text, ev) = rt::prepare(c.rt_ref, &files, &name, text, warn)?;
    if c.shifts {
        let doc = mzlab_core::json::parse(windows_doc(&name, &text, &[], None)?.as_bytes())?;
        let list = mzlab_core::manint::windows_list(&doc).unwrap_or(&[]);
        let first = list
            .first()
            .ok_or_else(|| Error::new("err.manint.channel"))?;
        let mut w = Out::default();
        mzlab_core::json::write_value(&mut w, first);
        if let (Some(m), true) = (c.max_shift, first.get("max_shift").is_none()) {
            // the flag is the default of a window that has none of its own
            w.0.pop();
            w.0 += &format!(",\"max_shift\":{m}}}");
        }
        return mzlab_core::manint::follow_text(&files, &w.0);
    }
    // the document is read once; the optional columns and the default `max_shift` go into it, whichever shape the file has
    let windows = windows_doc(&name, &text, &c.columns, c.max_shift)?;
    if !c.columns.iter().any(|n| n == "state") {
        // an area is integrated wherever the window is put: the word says which of them found a peak (detected, forced, absent)
        *warn += "hint: add --columns state to say per row whether the window was placed by you (forced), found by the engine (detected) or holds no peak (absent); the engine's own peaks: --auto; --columns engine adds area_pos and sn_engine, the area and sn of peak auto-lr\n";
    }
    if c.ions.is_none() {
        let csv = mzlab_core::manint::table_text(&files, &windows, c.sums)?;
        negative_note(&csv, warn);
        return rt::finish(csv, c.json, ev.as_deref());
    }
    let ev = ev.as_deref();
    ions_cmd::table(
        &files,
        &windows,
        (c.sums, c.json),
        &scales,
        warn,
        csv_to_json,
        ev,
    )
}

/// Logs the choice of `--columns state`: a window with a negative signed area is `forced` with the flag `negative_area`, never `detected`.
fn negative_note(csv: &str, warn: &mut String) {
    let neg = mzlab_core::manint::NEGATIVE_AREA;
    let n = csv.lines().filter(|l| l.contains(neg)).count();
    one::auto_note(csv, warn);
    if n > 0 {
        *warn += &format!("note: {n} window(s) with a negative area (more under the baseline than above it) are state forced, flag negative_area; area_pos is the part above the line\n");
    }
}

pub fn run(args: Vec<String>) -> Outcome {
    let c = match parse(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{}\n", help()).into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let mut warn = String::new();
    match table(&c, &mut warn) {
        Err(e) => {
            let mut o = Outcome::fail_error(&e);
            if e.key == "err.manint.windows" {
                o = o.with_hint(
                    "peak table FILE... --auto --out W.json writes a windows file to start from",
                );
            }
            o.stderr += &warn;
            o
        }
        Ok(t) => {
            let mut o = crate::emit(t, &c.out);
            o.stderr.insert_str(0, &warn);
            o
        }
    }
}

#[cfg(test)]
#[path = "manual_table_fullscan_tests.rs"]
mod fullscan_tests;
#[cfg(test)]
#[path = "manual_table_ions_tests.rs"]
mod ions_tests;
#[cfg(test)]
#[path = "manual_table_cmd_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "manual_table_traces_tests.rs"]
mod traces_tests;

#[cfg(test)]
#[path = "manual_table_rtref_tests.rs"]
mod rtref_tests;

#[cfg(test)]
#[path = "manual_table_guard_tests.rs"]
pub(crate) mod guard_tests;

#[cfg(test)]
#[path = "manual_table_ionratio_tests.rs"]
mod ionratio_tests;
