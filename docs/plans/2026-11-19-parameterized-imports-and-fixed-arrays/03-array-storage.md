# 03 Select array storage and preserve Rust layout

Choose one Rust storage representation for each concrete collection occurrence, including compiler-generated anonymous types. Use that decision for type emission, constraints and derives.

- **Asked for (user, 2026-11-19).** Plan opt-in arrays for closed fixed-size `SEQUENCE OF`.
- **Assumed.** Use a checked `u32` count bound for supported 32- and 64-bit targets. Keep indexed layout decisions by declaration and collection occurrence. Keep eligible cyclic edges vector-backed. Test internal enablement in this phase and expose the API after values and defaults are covered.
- **Out of scope.** New runtime traits, vector or set representation changes, ABI guarantees, and an array-specific heap or stack allocation policy.

## Assumptions

- Verify phase 2 is done. Run `cargo test --locked -p rasn-compiler-tests --test structured_types --test parameterized_imports`. Record test and warning counts. Save default Rust output for the shared fixture and existing named, inline, CHOICE and recursive collection fixtures.
- Inspect the named builder and template, inline unnesting and `type_to_tokens` in `generator/rasn/utils.rs`, `copy.rs`, and current validator recursion traversal. Verify the single default implementation or constructor paths used by `RasnBackend`, and confirm public `RasnConfig` struct literals still compile.
- Compare interval operations in `intermediate/encoding_rules/per_visible.rs` with linked constraint forms. Confirm the normalized constraint used for emission can represent an empty intersection distinctly from size zero.

## Implementation plan

1. Add a private default-off setting to `Rasn`. Prepare a single collection decision shared by generator paths. Determine exact cardinality from linked semantic constraints, including value references, intersections and unions, and check the codec-visible constraint agrees. Reuse sound existing interval logic and distinguish exact, empty, invalid and unproven cases. Keep extensible or otherwise unproven cases in their existing representation. Check nonnegativity and the portable count bound before token emission. Preserve valid schemas outside the array bound and use existing diagnostics when the compiler cannot represent their constraints.
2. Build the emitted Rust layout graph from the linked batch and its anonymous wrappers and aliases. Include existing inline field, tuple-wrapper, array and option edges. Treat existing boxed and heap-backed edges as breaks. Evaluate all candidate edges together and retain vectors on candidate edges inside cyclic strongly connected components, including size-zero edges. Use stable declaration and occurrence identities so module order cannot change the choice.
3. Feed final storage to named collection templates, inline sequence and choice fields, nested and anonymous element lowering, and recursion-dependent code. Retain the existing delegating wrappers, field and element attributes, and exact size constraint at the codec path. If an inner dimension needs its own constraint-bearing wrapper, reuse the anonymous wrapper path so both dimensions retain their effective constraints.
4. Feed the same decision and emitted element type into `copy.rs`. Infer `Copy` for array-backed collections only when the element and other wrapper fields can support it. Preserve explicit user annotation policy. Verify the default path and the backend's existing single-module and single-item entry points where they have sufficient linked context.

## Test plan

Put cardinality and layout tests in the Rust backend. Cover generated types through the compiler and existing structured-type harness.

| Test | Input | Expected | Rules out |
| --- | --- | --- | --- |
| `selects_fixed_sequence_storage` | Direct count 0, 1, 3, 33, 65,535, 65,536; named constant 3; `SIZE (1..3)` intersected with `SIZE (3..5)` | With the option, exact emitted array lengths; with defaults, vector wrappers and equivalent size attributes | Off-by-one, small-array assumptions and missed normalization |
| `distinguishes_invalid_and_variable_sizes` | Disjoint sizes 1 and 3, negative size, size `1..4`, union of sizes 1 and 3, open `1..MAX`, extensible `3, ...`, and an exact size of `4294967296` | Empty or invalid cases diagnosed; valid variable and extensible cases use sequences; oversized count never becomes an array and follows existing constraint representability policy | Treating contradiction as zero or choosing by host width or PER projection alone |
| `keeps_non_sequence_representations` | Fixed `SET OF`, fixed OCTET STRING and BIT STRING, and an exact subtype of an existing named unconstrained sequence | Existing set, string and named delegate representations | Substituting arrays for types with other semantics |
| `selects_inline_choice_and_nested_arrays` | Explicitly tagged field with a size-3 collection of size-2 collections; CHOICE with a size-1 collection; named collection of anonymous records | Type assertions for each dimension and anonymous wrapper, exact attributes, and encode/decode parity with matched vectors | Independent or incomplete inline lowering and dropped inner constraints |
| `retains_layout_breaks_in_cycles` | Optional self-recursive field through size-0 and size-1 lists; two modules with candidate list edges pointing at each other and a leaf alternative; independent size-3 Boolean collection | Cyclic candidate edges stay vector-backed; base cases instantiate and round-trip; independent collection becomes array in either order | Infinite-size layouts, zero-count exception or blanket disabling |
| `derives_copy_from_emitted_elements` | Size-33 Boolean collection and size-3 UTF8String collection; separate fixture requests `Default` on a size-33 array | First passes a `T: Copy` check; second lacks an inferred `Copy`; explicit Default request is retained and verified against the runtime toolchain's array Default support, with compiler rejection for an unavailable derive | Duplicate size logic, deriving Copy for heap elements, silent loss of user annotations |

## Verification

- Run `cargo test --locked -p rasn-compiler generator::rasn` and `cargo test --locked -p rasn-compiler-tests --test structured_types --test parameterized_imports`. Expected exit 0, with exact compile-time storage assertions and all pre-existing default-mode snapshots passing apart from reviewed semantic corrections from phases 1–2.
- Check the cross-target count boundary in the selector on the host and compile the representative generated binding as a library for `wasm32-unknown-unknown` during phase 5. Expected 65,536 remains eligible and a count above `u32::MAX` cannot emit an array.
- Ensure the public backend remains default-off and no phase-3-only API enables incomplete value/default emission.

## Verification results

### Assumptions

Before the change, all 14 focused generator tests and 20 structured-type snapshots passed using stock rustfmt. The released test runtime was `rasn 0.27.0`.

### Verification

- After integrating phases 1–3, `cargo test --offline --locked -p rasn-compiler --lib generator::rasn` passed 20 tests, including 6 new storage tests.
- `cargo test --offline --locked -p rasn-compiler-tests --test structured_types --test parameterized_imports --test specialization` passed 20, 6 and 9 tests respectively.
- The positive fixtures produced no ASN.1 diagnostics. Invalid sizes produced a diagnostic naming the declaration and preserved valid independent output.

### Deviations

The layout prepass tests reachability for candidate collection edges using the emitted graph. It records cyclic collections by owning declaration and collection shape. This gives the same cycle decision on candidate edges as a strongly connected component pass. Rust compilation of the representative 32-bit target remains part of phase 5.

### Found in review

Two structurally identical collections in the same module can have different layout outcomes. The regression asserts that a recursive field remains a vector while an independent list of the same element type becomes an array. Invalid size constraints stay contextual generator errors.

### Mutations

Forcing array mode off was caught by four new tests covering positive storage decisions, emit diagnostics, and recursive fallbacks.
