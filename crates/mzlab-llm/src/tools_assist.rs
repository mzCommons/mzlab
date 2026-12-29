//! The tools of the data assistant (`data_inspect`, `params_propose`, `table_check`, `table_rows`, `table_ms2`, `table_row`, `table_xic`, `series_qc`, `methods_text`, `ask_user`): read or propose only, never an edit
//! or a run. Their arguments are closed schemas; the answers are built by Rust (`inspection/1`, `param-proposal/1`, `tabcheck/1`). Used by `tools::catalog`.

use crate::tools::{object, quote, s, step_refs, Class, Tool};
use mzlab_core::step::Step;

/// The check ids of `tabcheck/1` (`docs/schemi/tabcheck-1.json`).
const CHECKS: &str = "[\"size\",\"blank\",\"contaminants\",\"qc_cv\",\"qc_intensity\",\"rt_drift\",\"duplicates\",\"adducts\",\"isotopes\",\"insource\",\"long_traces\",\"homologous\",\"missing\",\"structure\",\"polarity_units\"]";

/// The id of a row, as `table_rows` gives it.
fn row_id() -> String {
    "{\"type\":\"integer\",\"minimum\":0,\"description\":\"The id that table_rows gives.\"}"
        .to_string()
}

fn list(item: &str, max: usize) -> String {
    format!("{{\"type\":\"array\",\"items\":{item},\"maxItems\":{max}}}")
}

fn question() -> String {
    let props = [
        ("id", s("Short id of the question.")),
        ("text", "{\"type\":\"string\",\"minLength\":1}".to_string()),
        (
            "options",
            "{\"type\":\"array\",\"minItems\":2,\"maxItems\":8,\"items\":{\"type\":\"string\"}}"
                .to_string(),
        ),
    ];
    object(&props, &["id", "text", "options"])
}

/// A closed row filter: one column, one comparison, one value.
fn filter() -> String {
    let props = [
        ("column", s("Column of the table.")),
        (
            "op",
            "{\"enum\":[\"eq\",\"lt\",\"le\",\"gt\",\"ge\"]}".to_string(),
        ),
        (
            "value",
            "{\"anyOf\":[{\"type\":\"number\"},{\"type\":\"string\"}]}".to_string(),
        ),
    ];
    object(&props, &["column", "op", "value"])
}

/// The ten tools, in catalog order; `steps` is sorted by id.
pub fn tools(steps: &[&Step]) -> Vec<Tool> {
    let alias = list(&s("Alias of an open file."), 50);
    let rows = format!(
        "{{\"type\":\"integer\",\"minimum\":1,\"maximum\":50,\"default\":20,\"description\":{}}}",
        quote("At most 50 rows.")
    );
    let row =
        "{\"type\":\"integer\",\"minimum\":0,\"description\":\"The id that table_rows gives.\"}"
            .to_string();
    let peaks = format!(
        "{{\"type\":\"integer\",\"minimum\":1,\"maximum\":50,\"default\":30,\"description\":{}}}",
        quote("At most 50 peaks, the most intense.")
    );
    let change = "{\"type\":\"number\",\"exclusiveMinimum\":0,\"default\":0.5,\"description\":\"Change of its area that is flagged.\"}".to_string();
    let step_ids = list(&format!("{{\"enum\":{}}}", step_refs(steps)), 40);
    let ids = list(&s("Row id."), 50);
    let checks = list(&format!("{{\"enum\":{CHECKS}}}"), 15);
    vec![
        Tool { name: "data_inspect", class: Class::Read, description: "What each open file is (instrument, polarity, series, blanks and QC) as the inspection of the program; no raw data.", input_schema: object(&[("files", alias)], &[]) },
        Tool { name: "params_propose", class: Class::Propose, description: "Parameter values for the given steps from the rules of the program, each with its source, confidence and reason; shown as a proposal.", input_schema: object(&[("steps", step_ids)], &["steps"]) },
        Tool { name: "table_check", class: Class::Read, description: "The checks of the program on the feature table of the last run: flags and the numbers behind them.", input_schema: object(&[("checks", checks)], &[]) },
        Tool { name: "table_rows", class: Class::Read, description: "Reduced rows of the feature table, by id or by one filter; at most 50.", input_schema: object(&[("ids", ids), ("where", filter()), ("limit", rows)], &[]) },
        Tool { name: "table_ms2", class: Class::Read, description: "The MS2 peaks of one row of the feature table (m/z, relative intensity, the precursor), at most 50; the user agrees to this once, on the page, because spectra leave the computer.", input_schema: object(&[("id", row), ("limit", peaks)], &["id"]) },
        Tool { name: "table_row", class: Class::Read, description: "Everything the table knows about one row, reduced: quality, identity, the cells per file (area, apex RT, state) and, for a product, its status, kinship and change; no spectrum.", input_schema: object(&[("id", row_id())], &["id"]) },
        Tool { name: "table_xic", class: Class::Read, description: "The XIC of one row in each file, reduced to apex RT, height and area per file; no trace points.", input_schema: object(&[("id", row_id())], &["id"]) },
        Tool { name: "row_evidence", class: Class::Read, description: "What the last run knows of each row, joined by id: product, best library match, formula, blank and time 0, time course, in-source, and whether product table and library agree. null = no evidence, never zero; sources says what was joined. Take names and numbers of a row from here.", input_schema: object(&[("ids", list(&row_id(), 8))], &["ids"]) },
        Tool { name: "row_shortlist", class: Class::Propose, description: "Propose the rows to look at first, on a card. The others stay there in groups with a reason, and the user can put each back; nothing is deleted. Without ids: the products and the rows with a library match. keep = rows that must stay.", input_schema: object(&[("ids", list(&row_id(), 200)), ("keep", list(&row_id(), 200))], &[]) },
        Tool { name: "series_qc", class: Class::Read, description: "The quality of the series of the last run, file by file, each measure with its limit: peaks, total area, RT shift, blank signals and, with control, the area of the internal standard. show opens the plot of a file or row.", input_schema: object(&[("control", row_id()), ("control_change", change)], &[]) },
        Tool { name: "methods_text", class: Class::Propose, description: "The methods of the last run. Without text: the facts a methods text may state. With text (Markdown, English): it is shown with a Save button only if each number is in the facts, written as there; else the unknown numbers come back.", input_schema: object(&[("text", s("The whole methods text."))], &[]) },
        Tool { name: "ask_user", class: Class::Propose, description: "Ask the user up to 5 closed questions, never one the program can answer; the answer comes back as the tool result.", input_schema: object(&[("questions", format!("{{\"type\":\"array\",\"minItems\":1,\"maxItems\":5,\"items\":{}}}", question()))], &["questions"]) },
    ]
}
