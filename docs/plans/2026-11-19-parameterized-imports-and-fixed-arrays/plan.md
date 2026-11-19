# Parameterized ASN.1 imports and fixed-size Rust arrays

## Goal

Make imported ASN.1 parameterized types specialize correctly through the public compiler entry points. Add an opt-in Rust backend policy that uses ordinary arrays for eligible fixed-size `SEQUENCE OF` collections while preserving ASN.1 constraints and wire output. Verify both changes against the released runtime used by the compiler tests and the sibling runtime checkout. [Source proposal](../../parameterized-imports-and-fixed-arrays.md)

## Decisions

- **User, 2026-11-19.** Write a full implementation plan for the source proposal. Every phase below has an implementation and verification plan. The user requested execution with subagents and one commit per phase.
- **Inherited from the proposal.** Specialize in the linker, share semantic import classification across Rust and TypeScript, keep array generation opt-in, preserve the generated wrapper for a named collection, and reuse the runtime collection codec paths.
- **Proposed, Codex, 2026-11-19.** Support type and governed value actuals and preserve the working object-set forms. Implement name-based export visibility and re-exports for template resolution, with explicit diagnostics for unsupported selection forms. Diagnose recursive template expansion on first release. Ordinary recursive ASN.1 collections stay supported, including when array mode is on.
- **Proposed, Codex, 2026-11-19.** Expose opt-in as `RasnBackend::with_fixed_size_arrays(true)` via `Compiler::with_backend`. Use a host-independent `u32` count bound for the array option, with 32- and 64-bit Rust targets as its supported portability range. Preserve vector storage above that bound when the schema is otherwise representable. A count that fits the bound can still exceed the target's layout or practical stack budget for its element type.
- **Proposed, Codex, 2026-11-19.** Preserve the compiler's partial-output contract. Failed specializations and materialized declarations requiring them get contextual diagnostics and are omitted. The proc macro surfaces those diagnostics as compilation errors while retaining its handling of unrelated warnings.

## Baseline and checkout

The proposal was measured at `rasn@80cc22a` and `rasn-compiler@eab46f3`. Both HEADs matched during planning. The sibling compiler had local changes, including in its linker, Rust generator and REAL tests. Record the intended implementation base and status in both repos at execution time. Use an isolated checkout if the current edits belong to other work, and include their integration in the final checks when applicable. The compiler owns phases 1–4. Phase 5 spans both repos. Execution started after the compiler changes were committed as `81c97d8`. The runtime baseline was `80cc22a`. The four compiler phases are committed in the compiler checkout, and the final runtime verification and plan records are committed in the runtime checkout.

For each phase, capture baseline test totals by crate or test binary, compiler warning counts, fixture diagnostics, and generated output relevant to that phase. Use `cargo test --locked` with the filters in each phase, save the commands and logs, and compare post-change results with that phase's starting revision. Known dependency or toolchain failures belong in the results with their exact output. Rust formatting checks should cover changed files if the baseline has unrelated drift.

## Shared fixture

Reuse the proposal's `Templates` and `Consumer` schema. Add a second instance with caller count `1` alongside `Flags` with count `3`, direct declarations with the same element type and constraints, and a record with a trailing field for PER checks. The fixture must assert no compiler warnings, compile generated Rust, construct the values, and compare runtime behavior. It should cover a compiler source order reversal and use the same ASN.1 identifiers wherever a text codec uses them. Use smaller variants for focused tests.

## Out of scope

Public Rust generics, full X.683 coverage, generalized ASN.1 module identity or export validation for unrelated imports, legal recursive template materialization, fixed `SET OF`, boxed array storage, allocation-free decoding, a default storage change, and new CLI, WASM or proc-macro array options.

## Phases

1. [Resolve imported templates and classify imports](01-template-imports.md). Normalize header syntax and bind imports to declarations before either backend renders them.

   status: done
2. [Specialize in the correct ASN.1 environments](02-specialization.md). Bind and validate actuals, preserve the schema, and report failures through public entry points.

   status: done
3. [Select array storage and preserve Rust layout](03-array-storage.md). Establish cardinality, safe storage selection, and generated type metadata behind the backend option.

   status: done
4. [Generate values and defaults from the selected representation](04-array-values.md). Generate constructors for arrays, vectors and wrapped elements and validate their inputs.

   status: done
5. [Verify wire behavior and document the feature](05-integration.md). Run generated bindings against released and local runtimes and record compatibility and rollout limits.

   status: done

Phases 1 and 2 deliver imported specialization without arrays. Phase 3 builds the storage decision and can land internally. Expose the public method only with phase 4, when values and defaults also work. Phase 5 is the release verification gate.


## Compiler commits

| Phase | Commit |
| --- | --- |
| Template imports | `b87d892` |
| Specialization | `680097b` |
| Array storage selection | `ee8c94a` |
| Values and public opt-in | `0bfa1bd` |

The runtime commit containing this record closes phase 5.
