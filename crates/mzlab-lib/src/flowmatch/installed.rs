//! Which installed libraries a Flow match searches (FLOW-LIBSET, #6274): the `.mzlib` files of the user's library folder whose spectra have the polarity of the
//! run, in the order of their names, as one set (`flowmatch::match_text_set`). The list is plain data (name, version, SHA-256) so the plan and `prov/1` can state
//! exactly what was searched; the same function serves the site, the app and the CLI. Nothing is downloaded here: an empty list is the "no library" state.

use crate::libinfo::{LibInfo, Tech};
use crate::libset::MAX_LIBS;
use mzlab_core::json::Out;
use mzlab_picchi::sortc::SortC;

/// The ion mode of the run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Pos,
    Neg,
}

impl Mode {
    /// `pos` or `neg` (also `esi+`, `esi-`, `+`, `-`, any case).
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "pos" | "positive" | "esi+" | "+" => Some(Mode::Pos),
            "neg" | "negative" | "esi-" | "esi−" | "-" | "−" => Some(Mode::Neg),
            _ => None,
        }
    }
}

/// One installed library as it is offered to the choice.
pub struct Offer<'a> {
    pub name: &'a str,
    pub info: &'a LibInfo,
}

/// Whether the library serves a liquid-chromatography run in `mode`: it is not a GC-EI library and holds spectra of that polarity (a library that states no polarity
/// at all is kept for both, it is never silently left out).
fn serves(info: &LibInfo, mode: Mode) -> bool {
    if info.tech == Some(Tech::GcEi) {
        return false;
    }
    let own = match mode {
        Mode::Pos => info.pos,
        Mode::Neg => info.neg,
    };
    own > 0 || (info.pos == 0 && info.neg == 0)
}

/// The positions in `offers` of the libraries to search, in the order of their names (ties by position), at most `MAX_LIBS`.
pub fn choose(offers: &[Offer], mode: Mode) -> Vec<usize> {
    let mut k: Vec<usize> = (0..offers.len())
        .filter(|&i| serves(offers[i].info, mode))
        .collect();
    k.sortc_by(|&a, &b| offers[a].name.cmp(offers[b].name).then(a.cmp(&b)));
    k.truncate(MAX_LIBS);
    k
}

/// `installed-libs/1`: `mode`, `libraries` (name, version, sha256 of the source, as the plan and `prov/1` record them) and `none` (true when the list is empty: the caller
/// shows "no library installed" and the download offer of the Libraries window).
pub fn to_json(offers: &[Offer], picked: &[usize], mode: Mode) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"installed-libs/1\",\"mode\":")
        .str(if mode == Mode::Pos { "pos" } else { "neg" });
    o.raw(",\"none\":").raw(if picked.is_empty() { "true" } else { "false" });
    o.raw(",\"libraries\":[");
    for (n, &i) in picked.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" }).raw("{\"name\":").str(offers[i].name);
        o.raw(",\"version\":").str(&offers[i].info.version);
        o.raw(",\"sha256\":").str(&offers[i].info.sha256).raw("}");
    }
    o.raw("]}");
    o.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(pos: u32, neg: u32, tech: Option<Tech>) -> LibInfo {
        LibInfo { pos, neg, tech, version: "2026.1".into(), sha256: "ab".into(), ..LibInfo::default() }
    }

    #[test]
    fn the_polarity_and_the_technique_decide_and_the_names_order() {
        let (b, a, ei, both, none) = (
            info(0, 9, Some(Tech::LcMsms)),
            info(7, 0, Some(Tech::LcMsms)),
            info(5, 5, Some(Tech::GcEi)),
            info(3, 3, Some(Tech::LcMsms)),
            info(0, 0, None),
        );
        let offers = [
            Offer { name: "z-both.mzlib", info: &both },
            Offer { name: "b-neg.mzlib", info: &b },
            Offer { name: "a-pos.mzlib", info: &a },
            Offer { name: "ei.mzlib", info: &ei },
            Offer { name: "m-unstated.mzlib", info: &none },
        ];
        let names = |m| choose(&offers, m).iter().map(|&i| offers[i].name).collect::<Vec<_>>();
        assert_eq!(names(Mode::Pos), ["a-pos.mzlib", "m-unstated.mzlib", "z-both.mzlib"]);
        assert_eq!(names(Mode::Neg), ["b-neg.mzlib", "m-unstated.mzlib", "z-both.mzlib"]);
    }

    #[test]
    fn an_empty_choice_is_the_no_library_state() {
        let t = info(0, 4, Some(Tech::LcMsms));
        let offers = [Offer { name: "n.mzlib", info: &t }];
        let picked = choose(&offers, Mode::Pos);
        assert!(picked.is_empty());
        let j = to_json(&offers, &picked, Mode::Pos);
        assert_eq!(j, r#"{"schema":"installed-libs/1","mode":"pos","none":true,"libraries":[]}"#);
        let j = to_json(&offers, &choose(&offers, Mode::Neg), Mode::Neg);
        assert_eq!(
            j,
            r#"{"schema":"installed-libs/1","mode":"neg","none":false,"libraries":[{"name":"n.mzlib","version":"2026.1","sha256":"ab"}]}"#
        );
    }

    #[test]
    fn at_most_sixteen_libraries_are_searched() {
        let t = info(1, 0, Some(Tech::LcMsms));
        let names: Vec<String> = (0..20).map(|k| format!("l{k:02}.mzlib")).collect();
        let offers: Vec<Offer> = names.iter().map(|n| Offer { name: n, info: &t }).collect();
        assert_eq!(choose(&offers, Mode::Pos).len(), MAX_LIBS);
    }
}
