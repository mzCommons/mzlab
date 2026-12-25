//! One call of a role outside a conversation, made by the user from a page (the structure proposals of a feature card, `docs/agenti/llm-structures.md`):
//! the request of the role for the data the user has read, its log `llmlog/1` (a `sub` line with the prompt and request SHA-256, then every event of the
//! answer) and, for tests, the answer of a recording `llmreg/1`. One request per call of `request`; nothing is sent here. Used by the `.wasm` class `OneCall`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use crate::assist::{roles_for, Prompts, Role};
use crate::event::Event;
use crate::fake::{request_sha256, Replay};
use crate::log::Log;
use crate::provider::{Provider, Request};
use crate::text::quoted;

/// The role, its prompt, the log and the recording of the calls a page makes one click at a time.
pub struct OneCall {
    provider: Provider,
    role: Role,
    prompt: String,
    digest: String,
    log: Log,
    turn: u32,
    replay: Option<Replay>,
    last: Option<Request>,
}

impl OneCall {
    /// The role `name` of `roles_json` (`assist-roles/1`) for `provider`, with its prompt from `prompts`; a missing role or prompt is `err.llm.assist.call`.
    pub fn new(
        provider: Provider,
        roles_json: &str,
        prompts: &Prompts,
        name: &str,
    ) -> Result<OneCall> {
        let bad = |f: &str| Error::new("err.llm.assist.call").with("field", f);
        let role = roles_for(roles_json, &provider.id)?
            .into_iter()
            .find(|r| r.role == name)
            .ok_or_else(|| bad("role"))?;
        let prompt = prompts
            .prompt(&role.prompt_file)
            .ok_or_else(|| bad("prompt"))?;
        let digest = prompts.digest(&role.prompt_file).unwrap_or_default();
        Ok(OneCall {
            provider,
            role,
            prompt: prompt.to_string(),
            digest,
            log: Log::new(),
            turn: 0,
            replay: None,
            last: None,
        })
    }

    /// Answers the next requests from a recording; `strict` also compares the SHA-256 of each request.
    pub fn load(&mut self, text: &str, strict: bool) -> Result<usize> {
        let r = Replay::parse(text, strict)?;
        let n = r.len();
        self.replay = Some(r);
        Ok(n)
    }

    /// The request for `input` (the data blocks keyed by source); its `sub` line enters the log with the SHA-256 of the prompt and of the body.
    pub fn request(&mut self, input: &Value) -> Result<Request> {
        let req = crate::subcheck::request(&self.provider, &self.role, &self.prompt, input)?;
        self.turn += 1;
        let fields = [
            ("prompt_sha256", quoted(&self.digest)),
            ("request_sha256", quoted(&request_sha256(&req))),
            ("role", quoted(&self.role.role)),
        ];
        self.log.record(self.turn, "sub", &fields)?;
        self.last = Some(req.clone());
        Ok(req)
    }

    /// Whether a recording answers the requests (then nothing leaves the page).
    pub fn replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// The events the recording gives for the last request.
    pub fn replayed(&mut self) -> Result<Vec<Event>> {
        let req = self
            .last
            .as_ref()
            .ok_or_else(|| Error::new("err.llm.replay.format"))?;
        let r = self
            .replay
            .as_mut()
            .ok_or_else(|| Error::new("err.llm.replay.format"))?;
        r.respond(req)
    }

    /// One event of the answer to the last request, into the log.
    pub fn event(&mut self, e: &Event) -> Result<()> {
        self.log.event(self.turn, e)
    }

    /// The log `llmlog/1` of every call so far.
    pub fn log(&self) -> &str {
        self.log.text()
    }
}
