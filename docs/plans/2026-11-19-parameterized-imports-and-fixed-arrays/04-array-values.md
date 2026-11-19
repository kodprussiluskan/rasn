# 04 Generate values and defaults from the selected representation

Generate collection values with the storage, element constructor and constraints of their actual Rust declaration. Make the completed policy available through the Rust backend builder.

- **Asked for (user, 2026-11-19).** Plan array generation for collections with named values, nested values, defaults and CHOICE payloads.
- **Assumed.** Keep the current lazy/static initialization policy. Share element constructor selection with existing collection lowering and repair the reproduced vector constructor mismatch in the affected path. Publish `RasnBackend::with_fixed_size_arrays(true)` through `Compiler::with_backend`.
- **Out of scope.** New output modes, CLI and proc macro switches, and a broader constant-evaluation redesign.

## Assumptions

- Verify phase 3 is done. From the compiler root run `cargo test --locked -p rasn-compiler-tests --test structured_types --test parameterized_imports`. Record test and warning counts. Capture pre-change generated code for `Flags ::= SEQUENCE SIZE (3) OF BOOLEAN` and `flags Flags ::= {TRUE, FALSE, TRUE}`. Compare active generator behavior to the proposal's anonymous-element mismatch.
- Trace `generate_value` in the Rust builder, `value_to_tokens` and default helpers in `utils.rs`, and collection element linking in `validator/linking/mod.rs`. Confirm type information is available for zero-element values and follow named subtype wrappers to their actual storage.
- Confirm `Compiler::new_with_config`, CLI, WASM and proc macro constructors can keep default behavior without changing `RasnConfig`.

## Implementation plan

1. Resolve the target storage, element type and constructor from the declaration even when the value list is empty. Reuse existing value linking and selected wrapper information for aliases and nested collection dimensions.
2. Validate cardinality and propagate element linking errors before rendering. Preserve fitted array lengths exactly and emit bracket literals with per-element constructors. Emit existing vector and set constructors with the same element lowering. Use the result for top-level values, struct fields, default helpers and CHOICE payloads. Preserve lazy initialization, tags, identifiers and default omission semantics.
3. Add the fluent method to the Rust backend and a usage example with `Compiler::with_backend`. Test legacy `RasnConfig` struct literals, disabled calls and the unchanged public default. Exercise the same backend instance across sequential compiles if existing public paths allow reuse, so batch metadata does not leak.

## Test plan

Create `rasn-compiler-tests/tests/fixed_size_arrays.rs` for fixtures compiled with the public opt-in. Use existing compiled-fixture support where it can pass a configured backend. Otherwise use a small build-script fixture that includes the generated source.

| Test | Input | Expected | Rules out |
| --- | --- | --- | --- |
| `constructs_named_and_empty_collections` | Named values with three anonymous Boolean elements and zero Boolean elements, plus one collection of named Flag | Generated Rust compiles in both modes. Constructors use the declared element wrapper for each nonempty value and the declared type supplies the empty collection's element type | Vector or array of raw primitives where wrappers are required, first-element inference |
| `constructs_nested_choice_and_default_values` | A 2×2 Boolean matrix in a structured value, a size-3 collection CHOICE payload, and a size-3 Boolean field DEFAULT | Compile and inspect stored values. The default is reconstructed on decode, and explicit equivalent defaults encode identically to omitted values with matching identifiers | Wrong storage or wrapping on nested/default paths |
| `uses_underlying_wrapper_for_alias_value` | `Base ::= SEQUENCE OF Flag`; `Three ::= Base (SIZE (3))`; value with three Flags. Also test a subtype of a base already array-backed | Generated alias constructors use the referenced wrapper and preserve the alias constraint | Re-selecting array storage at the alias use |
| `rejects_invalid_collection_values` | Supply two and four items for size 3; supply a non-Boolean value in a BOOLEAN collection; test invalid default as well as top-level value | Contextual count or element diagnostic before Rust rendering, with failed output omitted according to compiler diagnostic policy | Silently skipped element errors or generated Rust type errors standing in for ASN.1 diagnostics |
| `requires_opt_in_for_public_arrays` | Compile the shared fixture through the default, explicit false and true backend paths | Default equals explicit false and uses sequences. True exposes `[Flag; 3]` and `[Flag; 1]`; both use unchanged wrapper and size metadata contracts | Public default or constructor drift |

## Verification

- Run `cargo test --locked -p rasn-compiler-tests --test fixed_size_arrays --test structured_types --test parameterized_imports`. Expected exit 0, positive fixtures compile and negative cases produce fixture assertions against the compiler diagnostics.
- Run `cargo test --locked --workspace` from the compiler root. Expected exit 0, and any snapshot corrections are limited to intended import, specialization or collection constructor behavior.
- Run `cargo build --locked -p rasn-compiler --bin rasn_compiler_cli --features cli` and `cargo check --locked -p rasn-compiler --target wasm32-unknown-unknown`. Expected exit 0, with the array behavior still opt-in exclusively through the Rust backend API.

## Verification results

### Assumptions

Phase 3 was committed as `ee8c94a`. The compiler's existing structured-type snapshots were the default-output baseline. The generated fixture uses released `rasn 0.27.0`.

### Verification

- The compiler test targets passed 3 public opt-in and diagnostic tests and all 20 structured-type snapshots.
- `cargo test --offline --manifest-path rasn-compiler-tests/tests/fixtures/fixed-arrays/Cargo.toml` passed 4 generated-binding tests covering constructors, imported types, named references, defaults, CHOICE values, nested arrays, optional fields, and aliases.
- The full compiler workspace passed 388 tests with 17 ignored. CLI and WebAssembly compiler builds passed with locked dependencies.

### Deviations

Direct single-item backend calls retain vector storage when batch layout metadata is unavailable. The compiler build-script fixture is run separately from the workspace and also covers qualified scalar defaults introduced by template specialization. The public opt-in and its limits are documented on `RasnBackend::with_fixed_size_arrays` in this commit.

### Found in review

A broad primitive-kind check changed diagnostics for existing REAL constants. The final check applies to collection elements and the existing REAL tests pass. Both omitted collection and scalar optional values now use typed field construction to keep the argument list valid. The public array option sees no analyzed layout when generating a single item directly, so that path retains vector indirection.
