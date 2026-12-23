//! `mzlab-cli peak auto TRACE.csv`: every peak of a high-resolution trace with its baseline, from `mzlab_core::peakq_auto::auto_integrate`, the
//! function behind the one-click integration of the page (`QUALITA.autoIntegrate`). The `--set` names are the snake_case of the page settings (`PK`).

use mzlab_core::area_unit::AreaUnit;
use mzlab_core::baseline::{floor, integrate_held, Baseline};
use mzlab_core::peakq_auto::{auto_integrate, AutoParams, AutoPeak};
use mzlab_core::peakq_auto_click::hr_click;
use mzlab_core::peakq_click::ClickGuard;

use crate::peaks_edges_cmd::trace;
use crate::plain::peak_area_cmd::{baseline_of, is_base};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli peak auto: every peak of a high-resolution trace with its baseline, as JSON.

usage: mzlab-cli peak auto TRACE.csv|- [--from MIN] [--to MIN] [--baseline zero|edges|line] [--area-unit s|min] [--set NAME=VALUE...]

  TRACE.csv    two columns, RT (min) and intensity; - = the standard input
  --from/--to  the stretch whose apexes count (default: the whole trace)
  --baseline   the baseline of the area of every peak: zero (default: any background under the peak is part of the area), edges (the line b0-b1
               found at the peak ends) or line (with --set base_y0, base_t0, base_y1, base_t1, see peak area --help)
  --area-unit  s = counts x s (default, as peak area), min = counts x min (the old unit)
  --set        numbers only; the page dialog: hr_smooth (points, odd), hr_sn; engine only: hr_prom (% of the tallest), hr_scans, hr_half (points, 0 = auto), hr_slope (%),
               and with --baseline line: base_y0, base_t0, base_y1, base_t1
  output       {\"schema\":\"peak-auto/1\",\"peaks\":[{\"t0\":MIN,\"t1\":MIN,\"b0\":COUNTS,\"b1\":COUNTS,\"area\":COUNTS_S,\"baseline\":MODE}...],\"choices\":[...]}; with edges b0/b1 are the detection baseline
               ends, with line the line at t0 and t1; with zero or line each peak also has \"below\" (COUNTS_S, the part under the line) and its area is the
               signed one against that line. With zero (the default) b0/b1 are not written (the area is measured from 0) and \"choices\" says so; base_*
               numbers with a baseline other than line are an error (exit 2)
  --set click=1  the page click: every peak with evidence and the guard of peak edges {ok,peaks:[{ok,t0,t1,b0,b1,apex,points,area,height,noise,sn,
                 refused,forced}],params,definitions}; exit 1 when no peak is kept; min_points=5 min_sn=3, force=1 keeps refused peaks

Many traces or files: `features FILE...` (or the Flow step features.detect) finds every high-resolution peak of many files in one call;
`peak table --auto` is the low-resolution engine (peak auto-lr), not this one; never one call per trace.";

fn set(p: &mut AutoParams, c: &mut (bool, ClickGuard), name: &str, v: &str) -> Result<(), String> {
    let n: f64 = v.parse().map_err(|_| format!("{name} needs a number"))?;
    if n < 0.0 {
        return Err(format!("{name} must not be negative"));
    }
    match name {
        "click" => c.0 = n != 0.0,
        "min_points" => c.1.min_points = n as usize,
        "min_sn" => c.1.min_sn = n,
        "force" => c.1.force = n != 0.0,
        "hr_smooth" => p.pick.smooth = n as usize,
        "hr_sn" => p.pick.snr = n,
        "hr_prom" => p.pick.rel_prominence = n / 100.0,
        "hr_scans" => p.pick.min_scans = n as usize,
        "hr_half" => p.half_window = n as usize,
        "hr_slope" => p.slope = n / 100.0,
        _ => return Err(format!("unknown parameter {name}")),
    }
    Ok(())
}

fn num(v: Option<String>, flag: &str) -> Result<f64, String> {
    v.and_then(|s| s.parse::<f64>().ok())
        .ok_or_else(|| format!("{flag} needs a number"))
}

/// One peak as JSON: edges keep the detection baseline ends; zero omits b0/b1 (logged in `choices`); a line writes its own ends.
fn peak_json(x: &[f64], y: &[f64], k: &AutoPeak, base: &Baseline, f: f64) -> String {
    if base.line_at(0.0).is_none() {
        return format!(
            "{{\"t0\":{},\"t1\":{},\"b0\":{},\"b1\":{},\"area\":{},\"baseline\":\"edges\"}}",
            x[k.lo],
            x[k.hi],
            k.base_lo,
            k.base_hi,
            k.area * f
        );
    }
    let z = floor(y);
    let at = |t: f64| base.at(t, z).unwrap_or(0.0);
    let r = integrate_held(x, y, k.lo, k.hi, at, base.corner(z));
    let ends = if base.name() == "zero" {
        String::new()
    } else {
        format!(",\"b0\":{},\"b1\":{}", at(x[k.lo]), at(x[k.hi]))
    };
    format!(
        "{{\"t0\":{},\"t1\":{}{ends},\"area\":{},\"baseline\":\"{}\",\"below\":{}}}",
        x[k.lo],
        x[k.hi],
        r.area * f,
        base.name(),
        r.below * f
    )
}

/// The click of the page: JSON on stdout, the evidence of each peak on stderr; no kept peak exits 1 and says how to keep them.
fn click_outcome(x: &[f64], y: &[f64], x0: f64, x1: f64, p: AutoParams, g: &ClickGuard) -> Outcome {
    let c = hr_click(x, y, x0, x1, p, g);
    let mut o = Outcome::ok(format!("{}\n", c.to_json()).into_bytes());
    let mut note = format!(
        "note: click on {x0}-{x1} min: {} peaks; guard min_points={} min_sn={} force={}\n",
        c.peaks.len(),
        g.min_points,
        g.min_sn,
        g.force
    );
    for k in &c.peaks {
        note += &format!(
            "  {}-{} min: {} points, S/N {}{}\n",
            k.t0,
            k.t1,
            k.points,
            k.sn.map_or("none (no noise)".to_string(), |v| format!("{v:.1}")),
            if k.refused.is_empty() {
                String::new()
            } else {
                format!(
                    ", refused {:?}{}",
                    k.refused,
                    if k.forced { " (forced)" } else { "" }
                )
            }
        );
    }
    if !c.ok() {
        o.code = crate::exit::DATA;
        note += if c.peaks.is_empty() {
            "no peak in the stretch\n"
        } else {
            "every peak refused; --set force=1 keeps them\n"
        };
    }
    o.stderr = note;
    o
}

// The one automatic choice, in the JSON and (for people) on stderr.
fn choices_of(zero: bool) -> (&'static str, String) {
    if zero {
        (
            "[{\"key\":\"b0_b1\",\"choice\":\"omitted\",\"reason\":\"baseline=zero: the area is measured from 0, so the detection baseline ends are not used\"}]",
            "baseline=zero: b0/b1 omitted\n".to_string(),
        )
    } else {
        ("[]", String::new())
    }
}

pub fn run(args: Vec<String>) -> Outcome {
    let mut it = args.into_iter();
    let (mut src, mut from, mut to, mut p) = (None, None, None, AutoParams::default());
    let mut bases = Vec::new();
    let mut unit = AreaUnit::default();
    let mut click = (false, ClickGuard::default());
    let res = (|| -> Result<(), String> {
        while let Some(a) = it.next() {
            match a.as_str() {
                "--from" => from = Some(num(it.next(), "--from")?),
                "--to" => to = Some(num(it.next(), "--to")?),
                "--area-unit" => {
                    unit = AreaUnit::parse(&it.next().ok_or("--area-unit needs s or min")?)?
                }
                "--baseline" => bases.push((
                    "baseline".to_string(),
                    it.next().ok_or("--baseline needs a mode")?,
                )),
                "--set" => {
                    let kv = it.next().ok_or("--set needs NAME=VALUE")?;
                    let (k, v) = kv.split_once('=').ok_or("--set needs NAME=VALUE")?;
                    if is_base(k) && k != "baseline" {
                        bases.push((k.to_string(), v.to_string()));
                    } else {
                        set(&mut p, &mut click, k, v)?;
                    }
                }
                "--help" | "-h" => return Err(String::new()),
                o if o.starts_with("--") => return Err(format!("unknown option {o}")),
                o => src = Some(o.to_string()),
            }
        }
        Ok(())
    })();
    match res {
        Err(e) if e.is_empty() => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
        Ok(()) => {}
    }
    let Some(src) = src else {
        return Outcome::fail("peak auto needs a trace (see --help)");
    };
    if click.0 && (!bases.is_empty() || unit != AreaUnit::default()) {
        return Outcome::fail("--set click=1 measures against the engine's own baseline in counts x s: drop --baseline, base_* and --area-unit");
    }
    let base = match baseline_of(&bases) {
        Ok(b) => b,
        Err(e) => return Outcome::fail(&e),
    };
    match trace(&src) {
        Err(e) => Outcome::fail(&e),
        Ok((x, y)) if click.0 => {
            let (x0, x1) = (from.unwrap_or(x[0]), to.unwrap_or(x[x.len() - 1]));
            click_outcome(&x, &y, x0, x1, p, &click.1)
        }
        Ok((x, y)) => {
            let (x0, x1) = (from.unwrap_or(x[0]), to.unwrap_or(x[x.len() - 1]));
            let f = unit.factor();
            let zero = base.name() == "zero";
            let rows: Vec<String> = auto_integrate(&x, &y, x0, x1, p)
                .iter()
                .map(|k| peak_json(&x, &y, k, &base, f))
                .collect();
            let (choices, note) = choices_of(zero);
            let mut o = Outcome::ok(
                format!(
                    "{{\"schema\":\"peak-auto/1\",\"peaks\":[{}],\"choices\":{choices}}}\n",
                    rows.join(",")
                )
                .into_bytes(),
            );
            o.stderr = note;
            o
        }
    }
}

#[cfg(test)]
#[path = "peaks_auto_cmd_tests.rs"]
mod tests;
