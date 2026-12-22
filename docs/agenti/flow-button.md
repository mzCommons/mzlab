# Guided Flow

The loader keeps the existing canvas route and creates a guided action next to Drawing.
Data checkboxes select open files. Trace visibility is the fallback for files without a Data checkbox. The action loads the three
flow-button scripts on demand. The dialog uses native modal focus and Escape.
An edit invalidates the previous preview. Only a successful current preflight enables Start.

The engine supplies file facts, roles, exclusions, steps, values and keys.
See [batch](flow-batch.md) and [attribution](attrib.md).
The UI reads the group table in OPFS using the existing table module. No new Wasm module.
The result keeps engine order and displays one expanded signal at a time.

The synthetic test in tests_e2e/e2e_flow_button.py isolates the interface from the engine.
For batch parity use tests_e2e/e2e_flow_web_batch.py. The synthetic test does not exercise native storage.
