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
        1.4287, 1.4831, 1.3657, 1.0968, 1.2500, 1.5501, 1.0968, 0.7491, 1.6972, 0.9980, 1.1460,
        1.6141, 1.0524, 1.0112, 0.5534, 0.6794, 0.9970, 1.1259, 0.7476, 1.0001, 1.6277, 1.0596,
        1.9917, 1.8888, 1.8096, 2.8333, 1.2855,
    ],
    ring: -0.6837,
    hydrogens: [
        1.5725, 1.7246, 0.3658, 0.1510, 0.0000, 0.0551, 0.8553, 1.1159, 1.3155,
    ],
    radical: 0.6794,
    no_parent: 0.1212,
    product: Role {
        absent: 0.6794,
        changed_absent: 0.6006,
        changed_same_only: 1.0602,
        changed_both: 0.2686,
        floor: -2.3063,
        weight: 0.5844,
        height_exp: 0.2375,
        mass_exp: 0.8157,
    },
    parent: Role {
        absent: 1.0093,
        changed_absent: 0.7025,
        changed_same_only: 0.7144,
        changed_both: -0.6002,
        floor: -2.5979,
        weight: 0.2185,
        height_exp: 0.1881,
        mass_exp: 0.1202,
    },
    count_exp: -0.4583,
};

/// Unit resolution.
pub(super) const UNIT: Weights = Weights {
    cut: [
        1.8071, 1.8069, 1.8076, 0.8378, 0.9343, 1.6055, 1.0895, 0.6264, 1.8324, 0.9462, 1.0081,
        1.5153, 1.0428, 0.9794, 0.5563, 0.7477, 1.0551, 0.9545, 0.8379, 1.0263, 1.7237, 1.0504,
        1.6917, 2.2785, 1.7461, 2.8335, 1.4553,
    ],
    ring: -0.1620,
    hydrogens: [
        1.2732, 1.2312, 0.7311, 0.2361, 0.0000, 0.1200, 0.7496, 1.4157, 1.3638,
    ],
    radical: 0.7478,
    no_parent: 0.1591,
    product: Role {
        absent: 0.6947,
        changed_absent: 0.5560,
        changed_same_only: 0.8098,
        changed_both: 0.5157,
        floor: -2.1902,
        weight: 0.2390,
        height_exp: 0.4963,
        mass_exp: 0.6269,
    },
    parent: Role {
        absent: 0.9696,
        changed_absent: 0.8478,
        changed_same_only: 0.8427,
        changed_both: -0.2484,
        floor: -2.5233,
        weight: 0.4376,
        height_exp: 0.2248,
        mass_exp: 0.2832,
    },
    count_exp: -0.4400,
};
