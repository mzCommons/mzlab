//! Reported shorthand only. No identity, confidence or stereochemistry inference.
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
}

pub(super) fn fields(name: &str, level: &str) -> [(&'static str, V); 9] {
    let d = parse(name.trim(), level.trim()).unwrap_or_else(|| Description {
        level: if name.contains(['|', '?']) || (name.contains('_') && name.contains('/')) {
            "ambiguous"
        } else {
            "unsupported"
        },
        ..Description::default()
    });
    [
        ("structureFormat", V::s("lipid-structure/1")),
        ("structureLevel", V::s(d.level)),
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

fn number(s: &str) -> Option<u32> {
    if s.len() > 3 || !s.bytes().all(|c| c.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0'))
    {
        return None;
    }
    s.parse().ok()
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

struct Part<'a> {
    c: u32,
    b: u32,
    link: &'static str,
    locants: &'a str,
}

fn part(mut s: &str, base: bool, amide: bool, ether: bool, sum: bool) -> Option<Part<'_>> {
    let mut link = if amide {
        "amide"
    } else if ether {
        "acyl"
    } else {
        "free"
    };
    if base {
        link = "base";
        if let Some((before, oxygen)) = s.split_once(';') {
            if !matches!(oxygen, "O" | "O2" | "O3") {
                return None;
            }
            s = before;
        } else if !sum {
            s = s.strip_prefix(['m', 'd', 't']).unwrap_or(s);
        }
    } else if ether {
        for prefix in ["O-", "P-"] {
            if let Some(rest) = s.strip_prefix(prefix) {
                link = prefix;
                s = rest;
                break;
            }
        }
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
        link,
        locants,
    })
}

fn parse<'a>(name: &'a str, level: &str) -> Option<Description<'a>> {
    if name.len() > 512 || level.len() > 64 {
        return None;
    }
    let (class, body) = name.split_once(char::is_whitespace).unwrap_or((name, ""));
    let (size, sphingo, ether) = match class {
        "FA" => (1, false, false),
        "LPC" | "LPE" | "LPA" | "LPG" | "LPI" | "LPS" | "MG" => (1, false, true),
        "PC" | "PE" | "PA" | "PG" | "PI" | "PS" | "DG" => (2, false, true),
        "TG" => (3, false, true),
        "Cer" | "HexCer" | "SM" => (2, true, false),
        _ => return None,
    };
    let cap = ceiling(level)?;
    let mut d = Description {
        class: Some(class),
        level: "class",
        ..Description::default()
    };
    if body.is_empty() {
        return Some(d);
    }
    let body = body.trim_start();
    let slash = body.contains('/');
    let count = body.split(['_', '/']).count();
    let sum = count == 1 && size > 1;
    if (!sum && count != size) || (body.contains('_') && (slash || sphingo)) {
        return None;
    }
    let mut c = 0;
    let mut b = 0;
    for (i, token) in body.split(['_', '/']).enumerate() {
        let p = part(token, sphingo && i == 0, sphingo && i == 1, ether, sum)?;
        c += p.c;
        b += p.b;
        if cap == 0 {
            continue;
        }
        if sum || cap == 1 {
            if matches!(p.link, "O-" | "P-") {
                d.links.push(p.link.into())
            }
            continue;
        }
        d.links.push(p.link.into());
        if cap < 4 && !p.locants.is_empty() {
            let (chain, rest) = token.split_once('(')?;
            let (_, suffix) = rest.split_once(')')?;
            d.chains.push(format!("{chain}{suffix}"));
            d.positions.push(String::new());
        } else {
            d.chains.push(token.into());
            d.positions.push(p.locants.into());
        }
    }
    if b + size as u32 > c {
        return None;
    }
    if cap == 0 {
        return Some(d);
    }
    d.totals = Some((c, b));
    (d.level, d.order) = if sum || cap == 1 {
        ("species", "unknown")
    } else if size == 1 {
        ("molecular", "single")
    } else if sphingo {
        ("molecular", "roles")
    } else if slash && class != "DG" && cap >= 3 {
        ("sn", "sn")
    } else {
        ("molecular", "unknown")
    };
    Some(d)
}

fn ceiling(level: &str) -> Option<u8> {
    Some(
        match level.to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
            "class" => 0,
            "species" | "species_level" => 1,
            "molecular" | "molecular_species" | "molecular_species_level" => 2,
            "sn" | "sn_position" => 3,
            "" | "structure_defined" | "full_structure" | "complete_structure" => 4,
            _ => return None,
        },
    )
}
