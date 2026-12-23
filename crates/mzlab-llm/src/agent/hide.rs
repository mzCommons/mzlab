//! «Hide file names» in the machine: what the page says goes in with the aliases of `names::Names`, a call comes out with the real names. Child of `agent`.

use mzlab_core::json::Value;

use super::{Call, State};
use crate::conv::{Part, Role};
use crate::names::Names;

/// `v` as the model may see it: every text of the page passes here before it enters the conversation.
pub(super) fn hidden(s: &mut State, v: Value) -> Value {
    if s.hiding {
        s.names.hide(&v)
    } else {
        v
    }
}

/// The arguments of a call as the page, the plan checker and the user need them: with the real names.
pub(super) fn shown(s: &State, c: &Call) -> Value {
    s.names.show_args(&c.name, &c.args)
}

fn hide_part(names: &mut Names, p: &mut Part, said: bool) {
    match p {
        Part::Text(t) if said => *t = names.hide_text(t),
        Part::Context(v) | Part::ToolCall { args: v, .. } | Part::ToolResult { content: v, .. } => {
            *v = names.hide(v)
        }
        _ => {}
    }
}

impl State {
    /// A `context/1` object that goes with the next user message.
    pub fn add_context(&mut self, context: Value) {
        self.context = Some(hidden(self, context));
    }

    /// «Hide file names»: the names of `v` (`names::Names`) leave as aliases, also from what the conversation already holds (the option may go on in the middle of
    /// it), and the calls that carry a plan come back with the real ones. The page says its names before every message and every result, because files open
    /// during a conversation. `null` = the option is off. What the user writes is theirs and stays as written.
    pub fn set_names(&mut self, v: &Value) {
        self.hiding = !matches!(v, Value::Null);
        if !self.hiding {
            return;
        }
        self.names.update(v);
        let names = &mut self.names;
        for m in &mut self.conv.messages {
            let said = m.role == Role::Assistant;
            m.parts.iter_mut().for_each(|p| hide_part(names, p, said));
        }
        self.results
            .iter_mut()
            .for_each(|p| hide_part(names, p, true));
        self.context = self.context.take().map(|c| names.hide(&c));
        super::sub::hide_waiting(self);
    }

    /// `v` with the hidden names replaced, for the input of a subagent; unchanged when nothing is hidden.
    pub fn hide(&mut self, v: Value) -> Value {
        hidden(self, v)
    }
}
