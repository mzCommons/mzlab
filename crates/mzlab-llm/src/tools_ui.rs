//! The tools with which the assistant uses the program: what is on screen, which commands there are, run one. No command is named here: the page answers
//! from its own registries (`flow/lazy/flow-llm-ui.js`), so a new command needs no change in the catalog.
use crate::tools::Class::{Read, Ui};
use crate::tools::{object, s, tool, Tool, UiTool};
use mzlab_core::json::Out;

fn ui_schema(ui: &[UiTool]) -> String {
    let mut o = Out::default();
    o.raw("{\"oneOf\":[");
    for (i, t) in ui.iter().enumerate() {
        if i > 0 {
            o.raw(",");
        }
        let props: Vec<(&str, String)> = t.args.iter().map(|(k, v)| (*k, v.to_string())).collect();
        let req: Vec<&str> = t.args.iter().map(|(k, _)| *k).collect();
        o.raw("{\"type\":\"object\",\"additionalProperties\":false,\"properties\":{\"show\":{\"const\":");
        o.str(t.name).raw("},\"args\":").raw(&object(&props, &req));
        o.raw("},\"required\":[\"show\",\"args\"],\"description\":")
            .str(t.description);
        o.raw(",\"x-action\":").str(t.action).raw("}");
    }
    o.raw("]}");
    o.0
}

fn panel_id() -> String {
    "{\"type\":\"integer\",\"description\":\"The id of a panel in ui_state.\"}".to_string()
}

fn run_command() -> String {
    let at = "{\"type\":\"number\",\"description\":\"Where on the panel: RT in min on a trace or a map, m/z on a spectrum.\"}";
    object(
        &[
            ("id", s("Id of the command or action.")),
            ("panel", panel_id()),
            ("at", at.to_string()),
        ],
        &["id"],
    )
}

#[rustfmt::skip]
pub(crate) fn tools(ui: &[UiTool]) -> Vec<Tool> {
    vec![
        tool("ui_show", Ui, "Show something in the interface; view-only actions.", ui_schema(ui)),
        tool("ui_state", Read, "What is on screen now: view, open files, panels with their id, side panel, open window, selected row, running job.", object(&[], &[])),
        tool("ui_commands", Read, "The commands of the program by id: those that work now with their name, the others with the reason. With `panel`, the actions of that panel.", object(&[("panel", panel_id())], &[])),
        tool("ui_run", Ui, "Run one command or panel action by the id ui_commands gives. It returns the new state, or the reason why it did nothing.", run_command()),
    ]
}
