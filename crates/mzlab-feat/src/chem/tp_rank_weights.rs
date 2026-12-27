//! The costs of `tp_rank`, fitted on pairs of standards of MassBank (CC BY 4.0) by scaffold-wise conditional likelihood. Written by a script: a new fit
//! replaces the whole file.

/// Kinds of bond: 0-2 C-C (both sp3, one flat, both flat), 3-5 C-N (sp3, acyl, flat carbon), 6-8 C-O (the same), 9-10 C-S (sp3, flat), 11-13 C-F, C-Cl,
/// C-Br or C-I, 14 N-N, 15 N-O, 16 S with O or N, 17 P-O, 18 P with others, 19 other single, 20-21 aromatic (C:C, with another element), 22-26 C=C, C=O,
/// other double, triple, S=O or P=O.
pub(super) const KINDS: usize = 27;
/// The energies the cuts are searched with, in units of 300 kJ/mol: rounded textbook averages.
pub(super) const PRIOR: [f64; KINDS] = [
    1.1533, 1.2333, 1.4000, 1.0167, 1.1333, 1.3333, 1.1933, 1.2000, 1.5333, 0.9067, 1.1000, 1.6167,
    1.0900, 0.9500, 0.5567, 0.6700, 0.9000, 1.1167, 0.8667, 1.0000, 1.7267, 1.5333, 2.0067, 2.5000,
    1.6667, 2.8333, 1.6667,
];

/// The costs of the peaks of one spectrum by what the other shows: the piece alone, the piece with the change, the same mass, both.
pub(super) struct Role {
    pub absent: f64,
    pub changed_absent: f64,
    pub changed_same_only: f64,
    pub changed_both: f64,
    /// Logit of the share of peaks no piece explains.
    pub floor: f64,
    /// Log of the weight of a peak, and how it grows with height and mass.
    pub weight: f64,
    pub height_exp: f64,
    pub mass_exp: f64,
}

pub(super) struct Weights {
    pub cut: [f64; KINDS],
    pub ring: f64,
    /// Hydrogens moved, -4 to +4.
    pub hydrogens: [f64; 9],
    pub radical: f64,
    pub no_parent: f64,
    pub product: Role,
    pub parent: Role,
    pub count_exp: f64,
}

/// Accurate mass.
pub(super) const HIGH: Weights = Weights {
    cut: [
        1.4193, 1.4738, 1.3610, 1.0975, 1.2413, 1.5502, 1.0975, 0.7413, 1.6994, 0.9934, 1.1463,
        1.6140, 1.0561, 1.0125, 0.5529, 0.6777, 0.9997, 1.1304, 0.7505, 0.9999, 1.6265, 1.0592,
        2.0181, 1.8822, 1.8082, 2.8333, 1.2793,
    ],
    ring: -0.6753,
    hydrogens: [
        1.5687, 1.7277, 0.3630, 0.1698, 0.0000, 0.0605, 0.8506, 1.1206, 1.3166,
    ],
    radical: 0.6758,
    no_parent: 0.1355,
    product: Role {
        absent: 0.6777,
        changed_absent: 0.6022,
        changed_same_only: 1.0843,
        changed_both: 0.2700,
        floor: -2.3032,
        weight: 0.5885,
        height_exp: 0.2342,
        mass_exp: 0.8236,
    },
    parent: Role {
        absent: 1.0362,
        changed_absent: 0.6911,
        changed_same_only: 0.7096,
        changed_both: -0.6025,
        floor: -2.5973,
        weight: 0.1995,
        height_exp: 0.1808,
        mass_exp: 0.1085,
    },
    count_exp: -0.4564,
};

/// Unit resolution.
pub(super) const UNIT: Weights = Weights {
    cut: [
        1.8305, 1.8350, 1.8257, 0.8239, 0.9044, 1.6263, 1.1159, 0.6612, 1.8344, 1.0377, 1.0457,
        1.5122, 1.0455, 0.9805, 0.5516, 0.7722, 1.0787, 0.9631, 0.8007, 1.0292, 1.6797, 1.0744,
        1.7228, 1.9488, 1.7625, 2.8335, 1.4212,
    ],
    ring: -0.2113,
    hydrogens: [
        1.3009, 1.2804, 0.7394, 0.2469, 0.0000, 0.1289, 0.7909, 1.3810, 1.3960,
    ],
    radical: 0.7630,
    no_parent: 0.1887,
    product: Role {
        absent: 0.7033,
        changed_absent: 0.4685,
        changed_same_only: 0.8395,
        changed_both: 0.5299,
        floor: -2.2326,
        weight: 0.2309,
        height_exp: 0.5013,
        mass_exp: 0.6345,
    },
    parent: Role {
        absent: 0.9602,
        changed_absent: 0.8106,
        changed_same_only: 0.8389,
        changed_both: -0.2432,
        floor: -2.5268,
        weight: 0.4642,
        height_exp: 0.2171,
        mass_exp: 0.2668,
    },
    count_exp: -0.4630,
};
