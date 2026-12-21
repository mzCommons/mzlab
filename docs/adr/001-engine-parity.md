# 001 · Engine parity and units

**Decision.** Share the Rust calculation between native code and WebAssembly. Convert physical quantities at explicit boundaries. A plotting preference must never change an integrated area.

**Reason.** Two implementations can drift. Two builds of one implementation can also agree on a wrong unit. Compare the builds and check a known value independently.

**Implementation.** The [ANDI-MS reader](../../crates/mzlab-lettori/src/andi/ms.rs) converts scan times from seconds to minutes for the index. The [feature quality integrator](../../crates/mzlab-feat/src/quality.rs) takes retention times in minutes and reports counts times seconds. For a triangle with heights 0, 10, 0 at 0, 1 and 2 seconds, the area is 10 count-seconds.

**Exceptions.** A single point in that integrator uses the supplied median interval in seconds. The [peak helper](../../crates/mzlab-picchi/src/peaks.rs) integrates nonnegative heights in the units of its input axis. Compare results only after matching the axis, baseline, clipping and boundaries. Rounded screen text is a presentation choice.

**Checks.** Run the [reader exercise](README.md#check-the-implementation) for native reference values and exact mzML parity. Passing the reader checks alone says nothing about the correctness of downstream integration.

**Replacement.** A [successor](README.md) changing units must identify affected readers, stored fields and conversions, and include a known-value regression case.
