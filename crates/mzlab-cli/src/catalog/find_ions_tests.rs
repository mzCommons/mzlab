//! `commands --find` for the ion scale of a trace (`trace xic --ions`, `peak noise --ions`, `peak table --ions`, `quant targets --ions`): the words of the task reach the command that has it.

use super::{search, words};

#[test]
fn the_ions_of_a_trace_and_its_noise_are_found_from_the_task() {
    for (q, want) in [
        (
            "the extracted ion chromatogram in ions per point with the dwell or fill time of the scan type",
            "trace xic",
        ),
        (
            "noise of an ion counting trace with a floor of one ion",
            "peak noise",
        ),
        (
            "area height and noise of every integrated peak in ions with the fill time of the scan type",
            "peak table",
        ),
        (
            "ions per cps of the integrations of a full scan file, the scan type is read from the scans",
            "peak table",
        ),
        (
            "how many ions is this summed ms2 spectrum made of, the fill time is in the file",
            "spectrum get",
        ),
        (
            "area and signal to noise in ions for a list of targets in every file with the factor of each file",
            "quant targets",
        ),
    ] {
        let got: Vec<String> = search(&words(q))
            .into_iter()
            .take(3)
            .map(|(it, _, _)| it.name)
            .collect();
        assert!(got.iter().any(|g| g == want), "{q:?}: {want} not in {got:?}");
    }
}

#[test]
fn neutral_loss_and_fragmentation_words_reach_their_commands() {
    for (q, want) in [
        ("neutral loss of a number", "ion match"),
        ("neutral losses of a number", "ion match"),
        ("fragmentation trees of an infusion", "msn graph"),
        ("fragmentation tree of an infusion", "msn graph"),
    ] {
        let hits = search(&words(q));
        assert!(
            hits.iter().take(5).any(|h| h.0.name == want),
            "{q}: {:?}",
            hits.iter().map(|h| h.0.name.clone()).collect::<Vec<_>>()
        );
    }
}
