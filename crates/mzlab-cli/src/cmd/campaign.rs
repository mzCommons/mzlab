//! The `campaign` commands: the Attributio campaign folder (`campaign.toml`) from the command line; today the Banco 2b save.

#[path = "../campaign_decide_cmd.rs"]
mod campaign_decide_cmd;

use super::Entry;

pub(crate) static TABLE: &[Entry] = &[Entry::new(
    "campaign decide",
    "mzlab-cli campaign decide FOLDER --decision JSON|FILE|- [--dry-run]   save a decision",
    campaign_decide_cmd::run,
)
.schema("decision-saved/1")
.exits(&[0, 1, 2, 4, 5, 6])];
