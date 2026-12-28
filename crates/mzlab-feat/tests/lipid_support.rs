//! Synthetic annotations. Peak IDs identify observations, not fragment masses.
use mzlab_feat::lipid_support::{classify, Candidate, Claim::*, Support};

const A: &str = "16:0";
const B: &str = "18:1";
const AB: Candidate = Candidate {
    reported: "PC 16:0/18:1",
    chains: &[A, B],
    ordered: true,
};
const BA: Candidate = Candidate {
    reported: "PC 18:1/16:0",
    chains: &[B, A],
    ordered: true,
};

#[test]
fn singleton_requires_independent_support_at_each_tier() {
    let evidence = [
        (0, SharedLoss),
        (1, Chain(A)),
        (2, Chain(B)),
        (3, Sn(A, 1)),
        (4, Sn(B, 2)),
    ];
    for n in 0..=evidence.len() {
        let result = classify(&[AB], &evidence[..n]);
        assert_eq!(result.reported, [AB.reported]);
        let expected = match n {
            0..=2 => Support::Unresolved,
            3..=4 => Support::Chains(vec![A, B]),
            _ => Support::Sn(vec![A, B]),
        };
        assert_eq!(result.supported, expected);
    }
    assert_eq!(
        classify(&[AB], &evidence[3..]).supported,
        Support::Unresolved
    );
}

#[test]
fn swapped_ties_keep_both_reports_and_only_common_support() {
    let evidence = [(0, Chain(A)), (1, Chain(B)), (2, Sn(A, 1)), (3, Sn(B, 2))];
    for group in [[AB, BA], [BA, AB]] {
        let result = classify(&group, &evidence);
        assert_eq!(result.reported, group.map(|c| c.reported));
        assert_eq!(result.supported, Support::Chains(vec![A, B]));
        assert_eq!(
            classify(&group, &[(0, SharedLoss)]).supported,
            Support::Unresolved
        );
    }
    let unordered = Candidate {
        reported: "PC 16:0_18:1",
        ordered: false,
        ..AB
    };
    assert_eq!(
        classify(&[unordered], &evidence).supported,
        Support::Chains(vec![A, B])
    );
    assert_eq!(
        classify(
            &[BA],
            &[(0, Chain(A)), (1, Chain(B)), (2, Sn(B, 1)), (3, Sn(A, 2))]
        )
        .supported,
        Support::Sn(vec![B, A])
    );
}

#[test]
fn shared_or_reused_observations_cannot_fill_missing_evidence() {
    for ambiguous in [SharedLoss, Chain(A), Sn(B, 2)] {
        let mut peaks = [(0, Chain(A)), (1, Chain(B)), (1, ambiguous), (1, Chain(B))];
        for _ in 0..2 {
            assert_eq!(classify(&[AB], &peaks).supported, Support::Unresolved);
            peaks.reverse();
        }
    }
    for extra in [(4, Sn(B, 1)), (4, Sn(B, 0)), (3, SharedLoss)] {
        let peaks = [
            (0, Chain(A)),
            (1, Chain(B)),
            (2, Sn(A, 1)),
            (3, Sn(B, 2)),
            extra,
        ];
        assert_eq!(
            classify(&[AB], &peaks).supported,
            Support::Chains(vec![A, B])
        );
    }
}

#[test]
fn incompatible_or_incomplete_chain_sets_abstain() {
    let different = Candidate {
        reported: "PC 16:1/18:0",
        chains: &["16:1", "18:0"],
        ordered: true,
    };
    let repeated = Candidate {
        reported: "PC 16:0/16:0",
        chains: &[A, A],
        ordered: true,
    };
    let peaks = [(0, Chain(A)), (1, Chain(B))];
    for group in [&[][..], &[AB, different], &[different, AB]] {
        assert_eq!(classify(group, &peaks).supported, Support::Unresolved);
    }
    assert_eq!(
        classify(&[repeated], &peaks[..1]).supported,
        Support::Unresolved
    );
    assert_eq!(
        classify(&[AB], &[(0, Chain(A)), (1, Chain(B)), (2, Chain("16:1"))]).supported,
        Support::Unresolved
    );
}
