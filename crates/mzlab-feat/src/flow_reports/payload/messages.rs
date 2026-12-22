//! Shared guidance for evidence gaps. Keys are the engines' original codes.
pub(super) fn action(code: &str) -> Option<&'static str> {
    Some(match code {
        "matrix" => "Supply a threshold for this sample matrix.",
        "constant" => "Check the feature with no variation.",
        "detection_limit" => "Check the detection limit against the threshold.",
        "threshold_above_calibration" => "Check the upper calibration bound.",
        "interval_touches_threshold" => "Review the uncertainty interval before deciding.",
        "missing_area" => "Check acquisition. Do not replace missing area with zero.",
        "zero_area" => "Zero area cannot be log transformed.",
        "negative_area" => "Check baseline correction before log transformation.",
        "missing_signal" => "Verify detection before using this area.",
        "missing_comparison" => "Check shared limits and eligible measurements.",
        "truncated" => "Narrow the target list to include all pairs.",
        "unknown" => "Supply group and batch labels.",
        "insufficient_evidence" => "Review track evidence and approved limits.",
        "unresolved_group_or_order" => "Supply group labels and injection order.",
        "missing_archive_inputs" => "Supply both search archives.",
        "missing_archive_row" => "Find the same target in both archives.",
        "missing_search_profile" | "incompatible_search_profiles" => {
            "Use the same search profile in both archives."
        }
        "fingerprint_mismatch" => "Verify the archive fingerprint.",
        "missing_source_spectrum" | "different_source_spectrum" => {
            "Compare searches of the same source spectrum."
        }
        "stale_evidence" | "missing_search_evidence" => "Repeat the search and save its evidence.",
        "missing_rule" => "Specify the decision rule and uncertainty.",
        "method" | "missing_method" | "missing_or_mismatched_method" => {
            "Check the method version for this sample."
        }
        "missing_scope" => "Supply the method version and sample matrix.",
        "threshold" => "Add a threshold for this target, method and matrix.",
        "threshold_source" => "Specify the threshold source and version.",
        "unit" => "Match the result and threshold units.",
        "dilution" => "Supply a positive dilution factor.",
        "unapproved_limits" => "Provide approved limits and their source.",
        "missing_bound" | "range" => "Check LOD, LOQ and both calibration bounds.",
        "unmeasured" | "missing_transition" => "Check acquisition and transition coverage.",
        "excluded_sample" => "Review the sample exclusion.",
        "partial_identity" => "Verify identity against a reference standard.",
        "not_calibrated" | "invalid_quantity" => "Check the calibration and result validity.",
        "outside_calibration" | "outside_shared_range" => {
            "Review the calibrated range before comparing."
        }
        "inconsistent_signal" | "ambiguous_detection" => "Reconcile the signal and censor flag.",
        "sensitivity" | "quantification_limit" => "Check sensitivity against the approved limits.",
        _ => return review_action(code),
    })
}

fn review_action(code: &str) -> Option<&'static str> {
    Some(match code {
        "missing_campaign" | "incomplete_history" => "Supply the missing campaign visits.",
        "needs_explicit_history" => "Provide an ordered campaign history.",
        "missing_controls" => "Supply background and drift checks with approved limits.",
        "drift" => "Check instrument drift against approved limits.",
        "background" => "Check background against approved limits.",
        "missing_alignment" => "Align retention times across visits.",
        "missing_metadata" | "method_change" | "matrix_change" | "sensitivity_change" => {
            "Verify method, matrix and sensitivity across visits."
        }
        "ambiguous_mapping" | "split_or_multiple" | "merge" => {
            "Resolve the track mapping for each visit."
        }
        "unassessable_channel" => "Verify acquisition, signal and area for this visit.",
        "no_common_coverage" => "Check both targets in the same eligible samples.",
        "no_aliquot" => "Replenish the sample or select another aliquot.",
        "no_new_question" => "Already covered. Skip this acquisition.",
        "incompatible_mode" => "Select a compatible acquisition mode.",
        "missing_cost" => "Set the acquisition cost.",
        "missing_targets" | "invalid_target" | "unlinked_target" => {
            "Link the acquisition to a valid target."
        }
        "missing_window" => "Set the retention window.",
        "unknown_capacity" | "cycle_capacity" => "Check available slots per cycle.",
        "unsupported_action" => "Select a supported follow-up action.",
        "missing_member" | "ambiguous_members" => {
            "Provide one reference and one treatment per pair."
        }
        "choose_two_groups" => "Select distinct reference and treatment groups.",
        "unusable_measurement" => "Check measurements on both sides of the pair.",
        "insufficient_pairs" => "Add independent matched aliquots.",
        "below_common_floor" | "censored" => "Review censoring against the shared reporting limit.",
        "too_few_features" | "too_few_samples" => {
            "Add eligible samples or complete features before fitting."
        }
        "incomplete_or_nonpositive" => {
            "Check for missing measurements separately from zero or negative areas."
        }
        "confounded" | "partial_overlap" => "Compare groups within shared batches.",
        "no_eligible_blank" => "Include an eligible blank of this type.",
        "no_measured_sample" => "Add a measured sample.",
        "blank_zero" => "Blank area is zero. Do not divide by it.",
        "blank_undetected" => "Check the blank detection limit.",
        "blank_unmeasured" => "Check the blank acquisition.",
        "previous_zero" => "Previous area is zero. Skip the carryover ratio.",
        "previous_unmeasured" | "no_previous" | "ambiguous_order" => {
            "Check the preceding injection and run order."
        }
        "too_few_controls" | "control_gap" => "Check control spacing and count.",
        "missing_start_control" | "missing_end_control" => "Bracket the interval with controls.",
        "missing_response" | "missing_start_response" => "Check the control response.",
        "zero_mean" => "Mean response is zero. Do not report CV.",
        "mass_error" | "retention" | "replicate_cv" | "residual" | "response" => {
            "Review this control against its approved limit."
        }
        _ => return None,
    })
}
