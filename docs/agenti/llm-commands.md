# The assistant uses the program (`ui_state`, `ui_commands`, `ui_run`)
Code: `flow/lazy/flow-llm-ui.js` (`F.llmUi`), schemas in `crates/mzlab-llm/src/tools_ui.rs`, permissions in `policy.rs`. General guide: `llm.md`.

- `ui_state`: what is on screen, as text and under 1 KB (view, open files, panels with id and zoom, side panel, open window, selected row, running job). With "Hide file names" the names go through `names.rs`.
- `ui_commands`: `ready` (id and name), `not_now` (reason and ids), `not_in_this_view`. With `panel`, the actions of that panel.
- `ui_run`: one id, with `panel` and `at` (RT in min on a trace or a map, m/z on a spectrum). It returns the new state, or the reason why it did nothing.
- No list of its own: it reads `BARRA.commands`, `AZIONI` and the buttons of the header, so a new command is there by itself, with its own reason when it cannot work. Never coordinates or clicks.
- With a window open only `window.close` runs.

## Questions to the user
- L1 (the default) asks once per request: a yes, or a plan that the user applied, holds until the next message of the user (`Counters.agreed`). `ui_run` asks nothing by itself: it changes the screen, and Undo takes it back.
- A command with `asks` in its registry (`actions.md`) has its own question each time: `"delete"` = for good, no Undo; `"send"` = data to another site.
- `F.llmFront` brings the chat in front for a card, then goes back to the view of before.

## What the user sees
- Each run is a line of the register "by assistant". The undo entries of one command become one, with "Undo" in the chat.
- On another view `F.llmAway` shows the last action, "Stop" and "Open chat".

Proof: `tests_e2e/e2e_llm_commands.py`, `tests_e2e/e2e_llm_names.py`, `cargo test -p mzlab-cli --lib llm_agent`.
