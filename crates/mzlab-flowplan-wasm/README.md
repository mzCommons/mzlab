# mzlab-flowplan-wasm

Browser build of `flow auto`: the plan compiler of the Flow button (`mzlab_core::flow::auto`) and the preset file `flow-presets/1`. `facts_of_info` turns a
`file info` document into the facts of one file; `flow_auto` returns the `flowauto/1` document that `mzlab-cli flow auto --json` writes, byte for byte.
It is a `.wasm` of its own (`flowplan`), never part of the page engine.
