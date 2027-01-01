//! The sections of the feature card, one per slot of `feature-slots/1`: its state in words, its facts, its chart, its source, or what fills it.

use mzlab_core::json::Value;

use super::{decide, num, svg, text, uv, Ctx, H};

const TITLE: [(&str, &str); 9] = [
    ("structure", "Structure"),
    ("xic", "Peak / XIC"),
    ("kinetics", "Kinetics"),
    ("ms2", "MS2"),
    ("isotopes", "Isotopes / adducts"),
    ("uv", "UV-Vis"),
    ("sim", "SIM / MRM"),
    ("link", "Link to parent"),
    ("semi", "Semi-quantitative estimate"),
];

const WHY: [(&str, &str); 8] = [
    ("no_identity", "This table holds no identity."),
    ("files_do_not_cover", "No file covers this feature."),
    (
        "no_time_axis",
        "The files have no time axis (two or more times are needed).",
    ),
    ("not_a_transition_table", "This is not a transition table."),
    (
        "no_standards",
        "No standards were given, so there is no estimate.",
    ),
    ("no_area", "This feature has no peak area to estimate from."),
    ("is_standard", "This feature is a standard itself."),
    (
        "not_estimated",
        "The estimate table has no line for this feature.",
    ),
];

/// The XIC slot: the cells by state, then the apex, the peak edges and the quality of `row/2`.
fn xic(o: &mut H, e: &Value, row: &Value) {
    o.p(false).n(num(e, "files"), 0).t(" files: ");
    for (k, (key, word)) in [
        ("detected", " detected"),
        ("filled", " filled"),
        ("targeted", " targeted"),
        ("absent", " absent"),
        ("na", " not acquired"),
    ]
    .iter()
    .enumerate()
    {
        o.t(if k == 0 { "" } else { ", " })
            .n(num(e, key), 0)
            .t(word);
    }
    let q = row.get("quality");
    let qn = |k| q.and_then(|q| num(q, k));
    o.t("</p>").p(true).t("Apex ").n(num(row, "rt"), 2);
    o.t(" min · peak edges ")
        .n(num(e, "rt_lo"), 2)
        .t("–")
        .n(num(e, "rt_hi"), 2);
    o.t(" min · S/N ")
        .n(qn("snr"), 1)
        .t(" · FWHM ")
        .n(qn("fwhm"), 1);
    o.t(" scans · shape ").n(qn("shape"), 2).t("</p>");
}

/// The MS2 slot: the table's MS2 file and every link of the `ms2links/1` with its provenance.
fn ms2(o: &mut H, e: &Value) {
    if let Some(f) = text(e, "file") {
        o.p(false).t("File ").e(f);
        if let Some(x) = num(e, "purity") {
            o.t(" · precursor purity ").n(Some(x), 2);
        }
        o.t("</p>");
    }
    for k in e.get("links").map_or(&[][..], Value::arr) {
        o.p(false)
            .e(text(k, "file").unwrap_or(""))
            .t(" · CE ")
            .n(num(k, "ce"), 1);
        o.t(" · apex ")
            .n(num(k, "apex_rt"), 2)
            .t(" min · ")
            .n(num(k, "n_scans"), 0);
        o.t(" scans · precursor ").n(num(k, "precursor"), 4).t(", ");
        o.e(text(k, "ion").unwrap_or(""))
            .t(if text(k, "by") == Some("user") {
                ", linked by the user</p>"
            } else {
                ", automatic</p>"
            });
        if let Some(s) = text(k, "sha256") {
            o.p(true).t("Index <code>").e(s).t("</code></p>");
        }
    }
}

/// The facts of a filled slot, as text: every number is the engine's, none is computed here.
fn facts(o: &mut H, slot: &str, e: &Value, row: &Value) {
    match slot {
        "structure" => {
            o.p(false).t("Neutral mass ").n(num(e, "neutral"), 4);
            if let Some(a) = text(e, "adduct") {
                o.t(", ").e(a);
            }
            let src = e.get("sources").map_or(&[][..], Value::arr);
            for (k, w) in src.iter().filter_map(Value::str).enumerate() {
                o.t(if k == 0 { ", from " } else { ", " }).e(w);
            }
            o.t("</p>");
        }
        "xic" => xic(o, e, row),
        "kinetics" => {
            o.p(false).n(num(e, "points"), 0).t(" points at ");
            for (k, t) in e
                .get("times_min")
                .map_or(&[][..], Value::arr)
                .iter()
                .enumerate()
            {
                o.t(if k == 0 { "" } else { ", " }).n(t.f64(), 1);
            }
            o.t(" min</p>");
        }
        "ms2" => ms2(o, e),
        "isotopes" => {
            o.p(false).t("M+1/M ").n(num(e, "iso_m1"), 3);
            if let Some(a) = text(e, "adduct") {
                o.t(", ").e(a);
            }
            if let Some(n) = num(e, "family_size") {
                o.t(", ").n(Some(n), 0).t(" ions in the family");
            }
            o.t("</p>");
        }
        "sim" => {
            o.p(false)
                .t("Q1 ")
                .n(num(e, "q1"), 3)
                .t(" → Q3 ")
                .n(num(e, "q3"), 3)
                .t("</p>");
        }
        "semi" => {
            o.p(false)
                .t("About ")
                .n(num(e, "estimate"), 3)
                .t(" ")
                .e(text(e, "unit").unwrap_or(""));
            o.t(" (90 % interval ")
                .n(num(e, "low"), 3)
                .t("–")
                .n(num(e, "high"), 3)
                .t(", ×")
                .n(num(e, "factor"), 2)
                .t(") · ")
                .e(text(e, "model").unwrap_or(""))
                .t(" model, ")
                .e(text(e, "domain").unwrap_or(""))
                .t(" the standards' retention range · not calibrated</p>");
        }
        _ => {}
    }
}

const NO_TRACES: &str = "<p class=\"m\">Chart: the .mzidx of the files were not read (mzlab-cli table card --index DIR, or open the files in the Data view).</p>";

/// The chart of a slot from the traces and the kinetics, or the line that says why there is none.
fn chart(o: &mut H, slot: &str, c: &Ctx) {
    match slot {
        "xic" => match &c.traces {
            Some(t) => svg::xic(o, t, c.samples, c.row),
            None => {
                o.t(NO_TRACES);
            }
        },
        "kinetics" => {
            if let Some(k) = c.kin {
                svg::kinetics(o, k, "area");
                svg::kinetics(o, k, "height");
                o.p(true).t("Each measure divided by its row maximum; mean with SD bars, replicates as small marks (hollow: absent, at 0); a time not acquired is a gap.</p>");
            }
        }
        "isotopes" | "ms2" => {
            let ms2 = slot == "ms2";
            let Some(t) = &c.traces else {
                o.t(NO_TRACES);
                return;
            };
            match t
                .get(if ms2 { "ms2" } else { "ms1" })
                .filter(|s| !s.is_null())
            {
                Some(s) => {
                    svg::sticks(o, s);
                    o.p(true).t(match num(t, "polarity") {
                        Some(x) if x < 0.0 => "negative ions",
                        Some(_) => "positive ions",
                        None => "polarity not recorded",
                    });
                    if ms2 {
                        let other = s.get("own").and_then(|x| x.bool()) == Some(false);
                        o.t(if other {
                            ", MS2 of a co-isolated ion, m/z "
                        } else {
                            ", precursor "
                        });
                        o.n(num(s, "prec"), 4);
                    } else {
                        o.t(", MS1 at ").n(num(s, "rt"), 2).t(" min");
                    }
                    o.t(", ").e(text(s, "file").unwrap_or("")).t("</p>");
                }
                None => {
                    o.p(true).t(if ms2 {
                        "No MS2 scan of this row in the files.</p>"
                    } else {
                        "No MS1 scan at the apex.</p>"
                    });
                }
            }
        }
        _ => {}
    }
}

pub(super) fn section(o: &mut H, s: &Value, c: &Ctx) {
    let slot = text(s, "slot").unwrap_or("");
    // a feature-uv/1 given with the page fills the UV-Vis slot, which the table alone never fills
    let uv = c.uv.as_ref().filter(|_| slot == "uv");
    // and the structures of a feature-decisions/1 (the accepted one, the drawing of interp/1) fill the Structure slot
    let st = (slot == "structure" && (c.accepted.is_some() || c.structure.is_some())).then_some(c);
    let link = (slot == "structure").then_some(&c.change);
    let state = if uv.is_some() || st.is_some() || link.is_some_and(|l| l.has_formula()) {
        "filled"
    } else {
        text(s, "state").unwrap_or("empty")
    };
    let title = TITLE.iter().find(|x| x.0 == slot).map_or(slot, |x| x.1);
    o.t("<section data-slot=\"")
        .e(slot)
        .t("\" data-state=\"")
        .e(state);
    o.t("\"><h2>").e(title).t(match state {
        "filled" => "<span>✓ filled</span></h2>",
        "na" => "<span>– not applicable</span></h2>",
        _ => "<span>○ empty</span></h2>",
    });
    if let Some(l) = link {
        l.line(o);
    }
    if let Some(u) = uv {
        uv::body(o, u);
    } else if let Some(c) = st {
        if let Some(e) = s.get("evidence").filter(|e| !e.is_null()) {
            facts(o, slot, e, c.row);
        }
        decide::structures(o, c.accepted.as_ref(), c.structure.as_ref());
    } else if state == "filled" {
        if let Some(e) = s.get("evidence").filter(|e| !e.is_null()) {
            facts(o, slot, e, c.row);
        }
        chart(o, slot, c);
        if let Some(src) = s.get("source").filter(|x| !x.is_null()) {
            o.p(true)
                .t("Source: ")
                .e(text(src, "output").unwrap_or("this table"));
            if let Some(w) = text(src, "step") {
                o.t(" · step <code>").e(w).t("</code>");
            }
            let n = src.get("files").map_or(0, |f| f.arr().len());
            // a slot read from the table itself names no file: no count then, not "0 input files"
            if n > 0 {
                o.t(" · ").i(n as u64).t(if n == 1 {
                    " input file"
                } else {
                    " input files"
                });
            }
            o.t("</p>");
        }
    } else {
        let why = text(s, "reason")
            .and_then(|r| WHY.iter().find(|x| x.0 == r))
            .map_or("Nothing in this table yet.", |x| x.1);
        o.p(false).t(why).t("</p>");
        let f = s.get("fill");
        let (step, cmd) = (
            f.and_then(|f| text(f, "step")),
            f.and_then(|f| text(f, "command")),
        );
        if state == "empty" && (step.is_some() || cmd.is_some()) {
            o.p(true).t("Fill it with ");
            if let Some(w) = step {
                o.t("step <code>").e(w).t("</code>");
            }
            if let Some(w) = cmd {
                o.t(if step.is_some() {
                    " or <code>"
                } else {
                    "<code>"
                })
                .e(w)
                .t("</code>");
            }
            o.t(".</p>");
        }
    }
    o.t("</section>");
}
