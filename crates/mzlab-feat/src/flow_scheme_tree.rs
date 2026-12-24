//! The main arc of every product of the transformation scheme (`flow_scheme`) and the column it gives: a tree from the parent, grown one product at a time
//! by the best arc that starts from a box already placed. The order: a single reaction from the parent, a network arc from another product, two reactions in a row
//! from the parent, a change no rule names, a network arc the time course speaks against.

use crate::flow_scheme::{Arc, Product};

fn class(a: &Arc) -> u8 {
    match (a.from == 0, a.kinetic == "against") {
        (true, _) if a.steps == 1 && !a.reactions.is_empty() => 0,
        (false, false) => 1,
        (true, _) if !a.reactions.is_empty() => 2,
        (true, _) => 3,
        (false, true) => 4,
    }
}

fn scope(a: &Arc) -> u8 {
    match a.scope.as_str() {
        "literature" => 0,
        "class" => 1,
        _ => 2,
    }
}

/// Marks one main arc per product the parent reaches and writes the generation of each product.
pub(crate) fn place(products: &mut [Product], arcs: &mut [Arc]) {
    loop {
        let best = arcs
            .iter()
            .enumerate()
            .filter(|(_, a)| products[a.to].generation.is_none())
            .filter_map(|(i, a)| {
                let from = products[a.from].generation?;
                let unsure = a.kinetic != "consistent";
                Some(((class(a), from, unsure, scope(a), a.from, a.to), i))
            })
            .min();
        let Some(((_, from, ..), i)) = best else {
            return;
        };
        arcs[i].main = true;
        products[arcs[i].to].generation = Some(from + arcs[i].steps.max(1));
    }
}
