//! Reported shorthand only, cut to the level its source supports. No identity, confidence or stereochemistry inference.
//! Notation: Liebisch et al. 2020, doi 10.1194/jlr.S120001025.
use super::model::V;

#[derive(Default)]
struct Description<'a> {
    class: Option<&'a str>,
    level: &'static str,
    order: &'static str,
    totals: Option<(u32, u32)>,
    chains: Vec<String>,
    links: Vec<String>,
    positions: Vec<String>,
    shorthand: Option<String>,
}

pub(super) fn fields(name: &str, level: &str) -> [(&'static str, V); 10] {
    let d = parse(name.trim(), level.trim()).unwrap_or_else(|| Description {
        level: if name.contains(['|', '?']) || (name.contains('_') && name.contains('/')) {
            "ambiguous"
        } else {
            "unsupported"
        },
        ..Description::default()
    });
    [
        ("structureFormat", V::s("lipid-structure/2")),
        ("structureLevel", V::s(d.level)),
        ("shorthand", d.shorthand.map_or(V::Null, V::Str)),
        ("lipidClass", d.class.map_or(V::Null, V::s)),
        ("totalCarbons", V::opt(d.totals.map(|t| t.0 as f64))),
        ("totalDoubleBonds", V::opt(d.totals.map(|t| t.1 as f64))),
        (
            "chainOrder",
            V::s(if d.order.is_empty() {
                "unknown"
            } else {
                d.order
            }),
        ),
        ("chains", V::List(d.chains)),
        ("linkages", V::List(d.links)),
        ("bondPositions", V::List(d.positions)),
    ]
}

/// What the class name fixes: chains, glycerol positions (0 without them), a sphingoid base, possible ethers.
struct Shape {
    chains: usize,
    slots: usize,
    base: bool,
    ether: bool,
}

fn shape(class: &str) -> Option<Shape> {
    let (chains, slots, base, ether) = match class {
        "FA" | "CAR" | "CE" | "NAE" => (1, 0, false, false),
        "LPC" | "LPE" | "LPA" | "LPG" | "LPI" | "LPS" => (1, 2, false, true),
        "MG" => (1, 3, false, true),
        "PC" | "PE" | "PA" | "PG" | "PI" | "PS" => (2, 2, false, true),
        "DG" => (2, 3, false, true),
        "BMP" => (2, 4, false, true),
        "TG" => (3, 3, false, true),
        "LCL" => (3, 4, false, true),
        "CL" => (4, 4, false, true),
        "SPB" => (1, 0, true, false),
        "Cer" | "CerP" | "HexCer" | "Hex2Cer" | "Hex3Cer" | "SHexCer" | "SM" => (2, 0, true, false),
        _ => return None,
    };
    Some(Shape {
        chains,
        slots,
        base,
        ether,
    })
}

fn number(s: &str) -> Option<u32> {
    if s.len() > 3 || !s.bytes().all(|c| c.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0'))
    {
        return None;
    }
    s.parse().ok()
}

/// `O`, `O2` of the standard, and `2O` of MZmine and MS-DIAL.
fn oxygens(s: &str) -> Option<u32> {
    match s.as_bytes() {
        b"O" => Some(1),
        [b'O', n @ b'2'..=b'9'] | [n @ b'2'..=b'9', b'O'] => Some(u32::from(n - b'0')),
        _ => None,
    }
}

fn positions(s: &str, c: u32, b: u32, vinyl: bool) -> Option<()> {
    let mut previous = u32::from(vinyl);
    let mut count = 0;
    for label in s.split(',') {
        let n = number(label.strip_suffix(['Z', 'E']).unwrap_or(label))?;
        if n <= previous || n >= c || (n == c - 1 && label.ends_with(['E', 'Z'])) {
            return None;
        }
        previous = n;
        count += 1;
    }
    (count == b).then_some(())
}

#[derive(Clone, Copy)]
struct Part<'a> {
    c: u32,
    b: u32,
    /// None: a sphingoid base whose oxygens the source did not write.
    o: Option<u32>,
    link: &'static str,
    /// Ether bonds a sum covers (`dO-` is two).
    ethers: usize,
    locants: &'a str,
}

const VACANT: Part<'static> = Part {
    c: 0,
    b: 0,
    o: Some(0),
    link: "vacant",
    ethers: 0,
    locants: "",
};

const MANY: [(&str, usize); 4] = [("", 1), ("d", 2), ("t", 3), ("e", 4)];

fn ether_prefix(s: &str, sum: bool) -> Option<(&str, &'static str, usize)> {
    let many = if sum { &MANY[..] } else { &MANY[..1] };
    many.iter().find_map(|(p, n)| {
        let s = s.strip_prefix(p)?;
        ["O-", "P-"]
            .into_iter()
            .find_map(|l| s.strip_prefix(l).map(|rest| (rest, l, *n)))
    })
}

fn part<'a>(mut s: &'a str, link: &'static str, ether: bool, sum: bool) -> Option<Part<'a>> {
    let (mut link, mut ethers) = (link, 0);
    let mut o = (link != "base").then_some(0);
    if let Some((before, oxygen)) = s.split_once(';') {
        o = Some(oxygens(oxygen)?);
        s = before;
    } else if link == "base"
        && let Some(n) = s
            .bytes()
            .next()
            .and_then(|c| b"mdt".iter().position(|x| *x == c))
    {
        o = Some(n as u32 + 1);
        s = &s[1..];
    }
    if ether && let Some((rest, l, n)) = ether_prefix(s, sum) {
        (s, link, ethers) = (rest, l, n);
    }
    let (c, rest) = s.split_once(':')?;
    let c = number(c)?;
    let (b, locants) = match rest.split_once('(') {
        None => (number(rest)?, ""),
        Some((b, p)) if !sum => {
            let b = number(b)?;
            let p = p.strip_suffix(')')?;
            positions(p, c, b, link == "P-")?;
            (b, p)
        }
        _ => return None,
    };
    (b + u32::from(link == "P-") < c).then_some(Part {
        c,
        b,
        o,
        link,
        ethers,
        locants,
    })
}

fn oxygen_text(o: u32) -> String {
    match o {
        0 => String::new(),
        1 => ";O".into(),
        n => format!(";O{n}"),
    }
}

/// One chain in standard notation.
fn chain_text(p: &Part, locants: bool) -> Option<String> {
    let ether = if p.ethers > 0 { p.link } else { "" };
    let at = if locants && !p.locants.is_empty() {
        format!("({})", p.locants)
    } else {
        String::new()
    };
    Some(format!("{ether}{}:{}{at}{}", p.c, p.b, oxygen_text(p.o?)))
}

fn parts<'a>(body: &'a str, k: &Shape) -> Option<(Vec<Part<'a>>, bool)> {
    let count = body.split(['_', '/']).count();
    let (slash, sum) = (body.contains('/'), count == 1 && k.chains > 1);
    let vacant = if slash && count == k.slots {
        k.slots - k.chains
    } else {
        0
    };
    if (!sum && count != k.chains + vacant) || (body.contains('_') && (slash || k.base)) {
        return None;
    }
    let list: Vec<_> = body
        .split(['_', '/'])
        .enumerate()
        .map(|(i, token)| match (k.base, i) {
            _ if vacant > 0 && token == "0:0" => Some(VACANT),
            (true, 0) => part(token, "base", false, sum),
            (true, _) => part(token, "amide", false, sum),
            _ => part(token, if k.ether { "acyl" } else { "free" }, k.ether, sum),
        })
        .collect::<Option<_>>()?;
    let empty = list.iter().filter(|p| p.link == "vacant").count();
    let ethers: usize = list.iter().map(|p| p.ethers).sum();
    (empty == vacant && ethers <= k.chains).then_some((list, sum))
}

/// Sum composition. The mass alone cannot tell a vinyl ether from an alkyl ether with one more double bond,
/// so a source that claims no more than the species loses the `P-`.
fn species(d: &mut Description, list: &[Part], class: &str, cap: u8, b: u32) {
    let ethers: usize = list.iter().map(|p| p.ethers).sum();
    let vinyl: usize = list
        .iter()
        .filter(|p| p.link == "P-")
        .map(|p| p.ethers)
        .sum();
    let c = list.iter().map(|p| p.c).sum();
    let (b, link) = if cap == 1 {
        (b + vinyl as u32, "O-")
    } else {
        (b, if vinyl > 0 { "P-" } else { "O-" })
    };
    d.links = vec![link.into(); ethers];
    d.totals = Some((c, b));
    (d.level, d.order) = ("species", "unknown");
    let o: Option<u32> = list.iter().map(|p| p.o).sum();
    let prefix = MANY
        .iter()
        .find(|m| m.1 == ethers)
        .map_or(String::new(), |m| format!("{}{link}", m.0));
    d.shorthand = o.map(|o| format!("{class} {prefix}{c}:{b}{}", oxygen_text(o)));
}

fn parse<'a>(name: &'a str, level: &str) -> Option<Description<'a>> {
    if name.len() > 512 || level.len() > 64 {
        return None;
    }
    let (class, body) = name.split_once(char::is_whitespace).unwrap_or((name, ""));
    let k = shape(class)?;
    let cap = ceiling(level)?;
    let mut d = Description {
        class: Some(class),
        level: "class",
        shorthand: Some(class.into()),
        ..Description::default()
    };
    if body.is_empty() {
        return Some(d);
    }
    let body = body.trim_start();
    let (mut list, sum) = parts(body, &k)?;
    let (c, b) = list.iter().fold((0, 0), |t, p| (t.0 + p.c, t.1 + p.b));
    if b + k.chains as u32 > c {
        return None;
    }
    if cap == 0 {
        return Some(d);
    }
    if sum || cap == 1 {
        species(&mut d, &list, class, cap, b);
        return Some(d);
    }
    d.totals = Some((c, b));
    // Fewer tokens than glycerol positions leave the vacant one unknown.
    let sn = body.contains('/') && list.len() == k.slots && cap >= 3;
    for (token, p) in body.split(['_', '/']).zip(&list) {
        if p.link == "vacant" && !sn {
            continue;
        }
        d.links.push(p.link.into());
        if cap < 4 && !p.locants.is_empty() {
            d.chains
                .push(token.replacen(&format!("({})", p.locants), "", 1));
            d.positions.push(String::new());
        } else {
            d.chains.push(token.into());
            d.positions.push(p.locants.into());
        }
    }
    (d.level, d.order) = match (sn, k.chains) {
        (true, _) => ("sn", "sn"),
        (_, 1) => ("molecular", "single"),
        _ if k.base => ("molecular", "roles"),
        _ => ("molecular", "unknown"),
    };
    if !sn {
        list.retain(|p| p.link != "vacant");
        if !k.base {
            // Without positions the order says nothing: ethers first, then by size, so equal lipids read equal.
            crate::sortc::by_key(&mut list, |p| {
                (p.ethers == 0, p.c, p.b, p.o, p.link, p.locants)
            });
        }
    }
    let texts: Option<Vec<_>> = list.iter().map(|p| chain_text(p, cap >= 4)).collect();
    let separator = if sn || k.base { "/" } else { "_" };
    d.shorthand = texts.map(|t| format!("{class} {}", t.join(separator)));
    Some(d)
}

/// Common shorthand of candidate labels, never evidence for a particular position.
/// Keep the alternatives intact and use at most unordered chains for a tie; without `chains` (no fragment shows them) at most the sum composition.
pub(crate) fn common_label(names: &[&str], chains: bool) -> Option<String> {
    let (first, others) = names.split_first()?;
    for cap in ["molecular", "species", "class"]
        .into_iter()
        .skip(usize::from(!chains))
    {
        let Some(label) = parse(first, cap)?.shorthand else {
            continue;
        };
        if others
            .iter()
            .all(|n| parse(n, cap).and_then(|d| d.shorthand).as_ref() == Some(&label))
        {
            return Some(label);
        }
    }
    None
}

fn ceiling(level: &str) -> Option<u8> {
    let level = level.to_ascii_lowercase().replace([' ', '-'], "_");
    Some(match level.strip_suffix("_level").unwrap_or(&level) {
        "class" => 0,
        "species" => 1,
        // `molec_species_level` is the identifier MZmine writes.
        "molecular" | "molecular_species" | "molec_species" => 2,
        "sn" | "sn_position" => 3,
        "" | "structure_defined" | "full_structure" | "complete_structure" => 4,
        _ => return None,
    })
}
