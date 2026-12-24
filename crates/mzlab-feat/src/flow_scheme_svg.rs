//! The figure of the transformation scheme (`flow_scheme`): columns by reactions from the parent, a box per product, elbow arrows along the main arcs with the
//! reaction over the line and the change of formula under it, dashed where only the network has the arc. The products no arc leads to stay in a box of their own.
//! Every coordinate comes from the scheme, so the bytes are the same on every platform.

use mzlab_core::cite::svg_metadata;

use crate::flow_scheme::{Arc, Product, Scheme};
use crate::sortc::SortC;

const BOX: (f64, f64) = (156.0, 64.0);
/// Between two columns: the words of a reaction fit here.
const GAP: f64 = 196.0;
const SLOT: f64 = 84.0;
/// From a box to the next among the products with no arc.
const STEP: f64 = BOX.0 + 14.0;
const MARGIN: f64 = 24.0;
/// From the box to the vertical part of an elbow.
const TRUNK: f64 = 22.0;
/// Letters of a reaction on one line, and lines over an arrow.
const WRAP: usize = 26;
const INK: &str = "#1a1a1a";
const MUTED: &str = "#595959";
const EXTRA: &str = "#9a9a9a";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A coordinate with one decimal at most.
fn c(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

fn label(x: f64, y: f64, attrs: &str, inner: &str) -> String {
    format!(
        "<text x=\"{}\" y=\"{}\"{attrs}>{inner}</text>\n",
        c(x),
        c(y)
    )
}

/// A formula with its counts as subscripts.
fn formula(f: &str) -> String {
    let mut out = String::new();
    let mut after = false;
    let mut rest = f;
    while let Some(first) = rest.chars().next() {
        let low = first.is_ascii_digit();
        let end = rest
            .find(|ch: char| ch.is_ascii_digit() != low)
            .unwrap_or(rest.len());
        let (part, tail) = rest.split_at(end);
        if low {
            out += &format!("<tspan dy=\"3\" font-size=\"9\">{part}</tspan>");
        } else if after {
            out += &format!("<tspan dy=\"-3\">{part}</tspan>");
        } else {
            out += part;
        }
        after = low;
        rest = tail;
    }
    out
}

fn wrap(s: &str) -> Vec<String> {
    let mut lines: Vec<String> = vec![String::new()];
    for w in s.split(' ') {
        let last = lines.last_mut().expect("never empty");
        if !last.is_empty() && last.chars().count() + 1 + w.chars().count() > WRAP {
            lines.push(w.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(w);
        }
    }
    lines
}

/// The words over an arrow: the first reaction and how many others give the same change.
fn reaction(a: &Arc) -> Vec<String> {
    match a.reactions.as_slice() {
        [] => Vec::new(),
        [one] => wrap(one),
        [first, others @ ..] => {
            let n = others.len();
            let s = if n == 1 { "" } else { "s" };
            wrap(&format!("{first} or\u{a0}{n}\u{a0}other{s}"))
        }
    }
}

/// The centre of every box: a leaf takes the next free row, a box with products of its own sits in the middle of them.
fn rows(s: &Scheme) -> (Vec<Option<f64>>, f64) {
    fn walk(k: usize, kids: &[Vec<usize>], y: &mut [Option<f64>], next: &mut f64) -> f64 {
        let at = if kids[k].is_empty() {
            let v = *next;
            *next += SLOT;
            v
        } else {
            let ys: Vec<f64> = kids[k].iter().map(|&j| walk(j, kids, y, next)).collect();
            (ys[0] + ys[ys.len() - 1]) / 2.0
        };
        y[k] = Some(at);
        at
    }
    let mut kids = vec![Vec::new(); s.products.len()];
    for a in s.arcs.iter().filter(|a| a.main) {
        kids[a.from].push(a.to);
    }
    for k in &mut kids {
        k.sortc_by(|&a, &b| {
            let (p, q) = (&s.products[a], &s.products[b]);
            p.mz.total_cmp(&q.mz)
                .then(p.rt.total_cmp(&q.rt))
                .then(p.id.cmp(&q.id))
        });
    }
    let mut y = vec![None; s.products.len()];
    let mut next = MARGIN + SLOT / 2.0;
    walk(0, &kids, &mut y, &mut next);
    (y, next - SLOT / 2.0)
}

fn card(p: &Product, x: f64, y: f64, parent: bool) -> String {
    let (fill, wide) = if parent {
        ("#eaf1f8", "2")
    } else {
        ("#ffffff", "1.2")
    };
    let mut o = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{fill}\" stroke=\"{INK}\" stroke-width=\"{wide}\"/>\n",
        c(x),
        c(y),
        c(BOX.0),
        c(BOX.1)
    );
    o += &label(
        x + 10.0,
        y + 19.0,
        " font-size=\"13\" font-weight=\"700\"",
        &esc(&p.name),
    );
    if !p.level.is_empty() {
        let attrs = format!(" text-anchor=\"end\" fill=\"{MUTED}\"");
        o += &label(
            x + BOX.0 - 10.0,
            y + 19.0,
            &attrs,
            &format!("Level {}", esc(&p.level)),
        );
    }
    if !p.formula.is_empty() {
        o += &label(x + 10.0, y + 37.0, "", &formula(&esc(&p.formula)));
    }
    let ion = format!("<tspan font-style=\"italic\">m/z</tspan> {:.4}", p.mz);
    o += &label(x + 10.0, y + 54.0, "", &ion);
    let rt = format!("{:.2} min", p.rt);
    o + &label(x + BOX.0 - 10.0, y + 54.0, " text-anchor=\"end\"", &rt)
}

fn head(x: f64, y: f64, (dx, dy): (f64, f64), colour: &str) -> String {
    let n = (dx * dx + dy * dy).sqrt().max(1e-9);
    let (ux, uy) = (dx / n, dy / n);
    let (bx, by) = (x - 9.0 * ux, y - 9.0 * uy);
    let p = |x: f64, y: f64| format!("{},{}", c(x), c(y));
    format!(
        "<polygon points=\"{} {} {}\" fill=\"{colour}\"/>\n",
        p(x, y),
        p(bx - 4.0 * uy, by + 4.0 * ux),
        p(bx + 4.0 * uy, by - 4.0 * ux)
    )
}

fn dash(a: &Arc) -> &'static str {
    if a.source.is_empty() {
        " stroke-dasharray=\"6 4\""
    } else {
        ""
    }
}

/// A main arc: out of the box, along the trunk, then level with the product, where the words are.
fn elbow(a: &Arc, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) -> String {
    let (sx, mid) = (x0 + BOX.0, x0 + BOX.0 + TRUNK);
    let line = if (y0 - y1).abs() < 0.05 {
        format!("M{} {}H{}", c(sx), c(y0), c(x1 - 8.0))
    } else {
        format!("M{} {}H{}V{}H{}", c(sx), c(y0), c(mid), c(y1), c(x1 - 8.0))
    };
    let mut o = format!(
        "<path d=\"{line}\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"1.4\"{}/>\n",
        dash(a)
    );
    o += &head(x1, y1, (1.0, 0.0), INK);
    let cx = x1 - (GAP - TRUNK) / 2.0 - 4.0;
    let words = reaction(a);
    let n = words.len();
    for (i, w) in words.iter().enumerate() {
        let y = y1 - 6.0 - 13.0 * (n - 1 - i) as f64;
        o += &label(cx, y, " font-size=\"11\" text-anchor=\"middle\"", &esc(w));
    }
    if !a.delta.is_empty() {
        let attrs = format!(" font-size=\"11\" text-anchor=\"middle\" fill=\"{MUTED}\"");
        o += &label(cx, y1 + 14.0, &attrs, &esc(&a.delta));
    }
    o
}

/// One of the other arcs: a thin straight line between the edges of the two boxes.
fn thin(a: &Arc, p: (f64, f64), q: (f64, f64)) -> String {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let k = |v: f64, half: f64| {
        if v == 0.0 {
            f64::INFINITY
        } else {
            half / v.abs()
        }
    };
    let edge = k(dx, BOX.0 / 2.0).min(k(dy, BOX.1 / 2.0)).min(0.5);
    let (m, h) = (BOX.0 / 2.0, 0.0);
    let (ax, ay) = (p.0 + m + dx * edge, p.1 + h + dy * edge);
    let (bx, by) = (q.0 + m - dx * edge, q.1 + h - dy * edge);
    format!(
        "<path d=\"M{} {}L{} {}\" fill=\"none\" stroke=\"{EXTRA}\"{}/>\n{}",
        c(ax),
        c(ay),
        c(bx),
        c(by),
        dash(a),
        head(bx, by, (dx, dy), EXTRA)
    )
}

/// The key of the two lines, only when the figure has both.
fn key(y: f64) -> String {
    let mut o = String::new();
    for (x, extra, words) in [
        (MARGIN, "", "change found by a rule or a formula"),
        (
            MARGIN + 270.0,
            " stroke-dasharray=\"6 4\"",
            "only in the network",
        ),
    ] {
        o += &format!(
            "<path d=\"M{} {}h34\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"1.4\"{extra}/>\n",
            c(x),
            c(y)
        );
        o += &label(x + 42.0, y + 4.0, " font-size=\"11\"", words);
    }
    o
}

/// The products no arc leads to, in a box of their own under the tree: its drawing and its height.
fn loose_box(loose: &[&Product], width: f64, top: f64) -> (String, f64) {
    let per = (((width - MARGIN * 2.0 - 14.0) / STEP).floor() as usize).max(1);
    let lines = loose.len().div_ceil(per) as f64;
    let high = 32.0 + lines * (BOX.1 + 14.0);
    // as wide as its boxes, never less than its heading
    let wide = (14.0 + STEP * loose.len().min(per) as f64).max(240.0);
    let mut body = format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"#f7f7f7\" stroke=\"{MUTED}\"/>\n",
        c(MARGIN),
        c(top),
        c(wide),
        c(high)
    );
    let attrs = " font-weight=\"700\"";
    body += &label(
        MARGIN + 14.0,
        top + 21.0,
        attrs,
        "Products with no reaction found",
    );
    for (i, p) in loose.iter().enumerate() {
        let (col, row) = ((i % per) as f64, (i / per) as f64);
        let (px, py) = (
            MARGIN + 14.0 + col * STEP,
            top + 32.0 + row * (BOX.1 + 14.0),
        );
        body += &card(p, px, py, false);
    }
    (body, high)
}

/// The SVG of the scheme; `all` draws also the arcs that are not the main one of their product.
pub(crate) fn svg(s: &Scheme, all: bool) -> String {
    let (y, tree) = rows(s);
    let columns = s
        .products
        .iter()
        .filter_map(|p| p.generation)
        .max()
        .unwrap_or(0);
    let left = |p: &Product| MARGIN + f64::from(p.generation.unwrap_or(0)) * (BOX.0 + GAP);
    let loose: Vec<&Product> = s
        .products
        .iter()
        .filter(|p| p.generation.is_none())
        .collect();
    let mut width = MARGIN * 2.0 + BOX.0 + f64::from(columns) * (BOX.0 + GAP);
    if !loose.is_empty() {
        width = width.max(MARGIN * 2.0 + (14.0 + STEP * loose.len().min(4) as f64).max(240.0));
    }
    let drawn: Vec<&Arc> = s.arcs.iter().filter(|a| a.main || all).collect();
    let both =
        drawn.iter().any(|a| a.source.is_empty()) && drawn.iter().any(|a| !a.source.is_empty());
    if both {
        width = width.max(520.0);
    }

    let mut body = String::new();
    let place = |i: usize| y[i].map(|v| (left(&s.products[i]), v));
    for a in drawn.iter().filter(|a| !a.main) {
        if let (Some(p), Some(q)) = (place(a.from), place(a.to)) {
            body += &thin(a, p, q);
        }
    }
    for a in drawn.iter().filter(|a| a.main) {
        if let (Some(p), Some(q)) = (place(a.from), place(a.to)) {
            body += &elbow(a, p, q);
        }
    }
    for (i, p) in s.products.iter().enumerate() {
        if let Some((px, py)) = place(i) {
            body += &card(p, px, py - BOX.1 / 2.0, i == 0);
        }
    }
    let mut bottom = tree;
    if both {
        body += &key(bottom + 14.0);
        bottom += 30.0;
    }
    if !loose.is_empty() {
        let (drawn_box, high) = loose_box(&loose, width, bottom + 8.0);
        body += &drawn_box;
        bottom += 8.0 + high;
    }
    let (w, h) = (c(width), c(bottom + MARGIN));
    let n = s.products.len() - 1;
    let said = format!(
        "{n} products, {} linked to the parent in {columns} steps at most",
        n - loose.len()
    );
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" role=\"img\" font-family=\"Arial, Helvetica, sans-serif\" font-size=\"12\" fill=\"{INK}\">\n<title>Transformation scheme</title>\n<desc>{said}</desc>\n{}\n<rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>\n{body}</svg>\n",
        svg_metadata()
    )
}
