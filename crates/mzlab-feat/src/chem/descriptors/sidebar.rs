//! Optional fields of mol measure. Use the actual Kekulé graph for rings and
//! multiple bonds. Check nominal parity only for a validated neutral parent.
use mzlab_core::json::{round, Out};
use mzlab_mol::Mol;

struct Parent {
    mol: Mol,
    delta: i8,
}

fn parent(m: &Mol) -> Result<Parent, &'static str> {
    if m.piece_members().len() != 1 {
        return Err("disconnected");
    }
    if m.atoms.iter().any(|a| a.rad != 0) {
        return Err("radical");
    }
    let mut charged = m.atoms.iter().enumerate().filter(|(_, a)| a.chg != 0);
    let mut mol = m.clone();
    let mut delta = 0;
    if let Some((i, site)) = charged.next() {
        if charged.next().is_some() || !matches!(site.chg, -1 | 1) {
            return Err("multipleCharges");
        }
        let a = &mut mol.atoms[i];
        // Never delete an explicit H (possibly labelled), infer a tautomer
        // or neutralise a permanent charge by changing the bond orders.
        match (site.el.as_str(), site.chg) {
            ("N" | "O", 1) if site.h > 0 => a.h -= 1,
            ("O" | "S", -1) if site.h == 0 => a.h = 1,
            _ => return Err("ambiguousIon"),
        }
        delta = -site.chg;
        a.chg = 0;
    }
    let mut valence: Vec<u32> = mol.atoms.iter().map(|a| u32::from(a.h)).collect();
    for b in &mol.bonds {
        valence[b.a as usize] += u32::from(b.o);
        valence[b.b as usize] += u32::from(b.o);
    }
    for (a, v) in mol.atoms.iter().zip(valence) {
        let expected = match a.el.as_str() {
            "C" => 4,
            "N" => 3,
            "O" | "S" => 2,
            "H" | "F" | "Cl" | "Br" | "I" => 1,
            _ => return Err("element"),
        };
        if v != expected {
            return Err("valence");
        }
    }
    Ok(Parent { mol, delta })
}

pub(super) fn write(out: &mut Out, m: &Mol, nominal: u64) {
    out.raw(",\"sidebar\":{\"dbe\":");
    let Parent { mol, delta } = match parent(m) {
        Ok(p) => p,
        Err(reason) => {
            out.raw("null,\"nitrogenRule\":null,\"neutral\":null,\"reason\":")
                .str(reason)
                .raw("}");
            return;
        }
    };
    let orders: i64 = mol.bonds.iter().map(|b| i64::from(b.o)).sum();
    out.int(1 + orders - mol.atoms.len() as i64)
        .raw(",\"nitrogenRule\":");
    if mol.atoms.iter().any(|a| a.iso != 0) {
        out.raw("null,\"reason\":\"isotope\"");
    } else {
        let n = mol.atoms.iter().filter(|a| a.el == "N").count();
        let odd = (nominal as i64 + i64::from(delta)) % 2 != 0;
        out.raw(if odd == (n % 2 != 0) { "true" } else { "false" });
    }
    out.raw(",\"neutral\":{\"hydrogenDelta\":")
        .int(i64::from(delta));
    let d = mol.descriptors();
    out.raw(",\"logp\":").num(round(d.logp, 4));
    out.raw(",\"tpsa\":").num(round(d.tpsa, 4));
    out.raw(",\"hbd\":").int(i64::from(d.hbd));
    out.raw(",\"hba\":").int(i64::from(d.hba));
    // Draw uses the same neutral graph for its OpenChemLib logS estimate.
    if delta != 0 {
        out.raw(",\"molfile\":").str(&mol.to_molfile("neutral"));
    }
    out.raw("}}");
}
