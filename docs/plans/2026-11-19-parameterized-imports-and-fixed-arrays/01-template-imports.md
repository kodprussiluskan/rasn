# 01 Resolve imported templates and classify imports

Imported template names should resolve to their defining declarations and disappear from generated imports once identified as compile-time dependencies. Ordinary and external imports continue through their existing backend paths.

- **Asked for (user, 2026-11-19).** Plan the imported-parameterized-type work in the proposal.
- **Assumed.** Resolve direct and uniquely re-exported templates by module name. Apply the visibility rules to template lookups and leave ordinary external binding behavior on its existing path. Defer selection options or assigned-identifier cases that need a new module identity model and diagnose them when encountered in template resolution.
- **Out of scope.** Binding actual arguments and selecting storage.

## Assumptions

- Run `git -C ../rasn-compiler status --short` from the runtime checkout. Record the intended starting tree using the baseline instructions in [the plan](plan.md).
- From the compiler root run `cargo test --locked -p rasn-compiler module_header` and `cargo test --locked -p rasn-compiler-tests --test parameterization`. Record the tests selected and warning totals. Capture before-output for a literal imported `List{BOOLEAN}` in both backends with wildcard mode off and on in Rust. Confirm failures with a public compiler call, including whether output contains a missing Rust item.
- Check the header parser's handling of omitted exports, `EXPORTS ALL;`, `EXPORTS;`, and explicit lists before using those distinctions in lookup. [X.680 §§13.13–13.20](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.680-202102-I%21%21PDF-E&lang=e&type=items#page=42)

## Implementation plan

1. In `lexer/module_header.rs`, consume empty braces as separate tokens with the existing whitespace and comment parser in import and export lists. Keep the normalized identifier.
2. In `validator/scope.rs`, resolve template references with the existing local/formal and import lookup. Check selected imports and export visibility, including qualified selection on collision. Follow a unique re-export to its defining declaration and track visited import hops. For declarations outside the supplied sources, retain existing ordinary imports and require a source definition for specialization.
3. Classify imports against resolved declaration identity before rendering while the batch still holds all template declarations and module headers. Carry enough information to distinguish a compile-time template from a materialized or unresolved external dependency. Reuse the Rust and TypeScript batch hooks and preserve the public `Backend` trait signatures. Retain existing behavior for standalone generation when cross-module metadata is unavailable.
4. Filter compile-time imports per symbol in `generator/rasn/mod.rs` and `generator/typescript/mod.rs`. Decide wildcard mode after filtering and omit a generated import when the entire list was templates. Remove the literal-brace heuristic. Preserve ordinary dependencies in mixed lists and continue emitting usable modules when a re-export intermediary contains only imports and exports.

## Test plan

Add parser and scope tests in the compiler crate. Add public-path cases under `rasn-compiler-tests/tests/parameterized_imports.rs`, reusing the existing generation harness where it can assert diagnostics and compiled bindings.

| Test | Input | Expected | Rules out |
| --- | --- | --- | --- |
| `normalizes_template_symbols` | `List`, `List{}`, `List { }`, and `List { /* marker */ }` in imports and export lists | Stored symbol is `List` for each | Adjacent-token requirement |
| `omits_template_only_import` | Source exports only `List{T} ::= SEQUENCE OF T`; caller instantiates with `BOOLEAN` | Both outputs contain the concrete use and no template import; generated Rust compiles in both wildcard settings | Dangling named and wildcard imports |
| `keeps_mixed_and_external_imports` | Import local template `List` and ordinary `Flag` from one source; separately use a pre-supplied Rust binding `ExternalFlag` | `Flag` and `ExternalFlag` remain usable; no import specifically names the template | Dropping a live dependency |
| `uses_qualified_template_on_collision` | `Left.List` and `Right.List` have sizes 2 and 3; consumer imports both | Qualified instances retain sizes 2 and 3; unqualified `List{BOOLEAN}` raises an ambiguity diagnostic | Lookup by spelling or module order |
| `resolves_template_reexport_to_owner` | Origin exports `List`, a middle module imports it and re-exports it, and a consumer imports through the middle. Repeat with explicit list, `EXPORTS ALL;`, and omitted exports | Each resolves to Origin and emits no template import, including with reversed inputs | Losing owner identity through re-exports or requiring the middle to have generated declarations |
| `diagnoses_invalid_template_paths` | `EXPORTS;` in the source, qualifier absent from the caller's imports, a re-export of two same-named imports, and a circular re-export with an unrelated concrete type as a control | Contextual diagnostic for visibility, ambiguity, or cycle respectively; no concrete body for the failed use | Bypassed exports, arbitrary selection, or looping lookup |

## Verification

- Run `cargo test --locked -p rasn-compiler module_header`, `cargo test --locked -p rasn-compiler validator`, and `cargo test --locked -p rasn-compiler-tests --test parameterization --test parameterized_imports`. Expected exit 0 with pre-existing object-set fixtures passing and no new positive-fixture diagnostics.
- Inspect the Rust and TypeScript fixture output asserted by the tests. Expected no abstract-template import, live imports for ordinary bindings, and no unrelated snapshot churn. A standalone TypeScript type-check is part of phase 5.

## Verification results

### Assumptions

The compiler working tree was clean at `81c97d8` when this run began. The header regression failed against the original parser. Rustfmt's user configuration initially changed unrelated snapshots. The passing verification used an empty `XDG_CONFIG_HOME` to use stock formatting.

### Verification

- `cargo test --offline --locked -p rasn-compiler --lib module_header` passed 9 tests.
- `cargo test --offline --locked -p rasn-compiler --lib validator` passed 2 tests.
- `cargo test --offline --locked -p rasn-compiler-tests --test parameterization --test parameterized_imports` passed 3 existing tests and 6 new tests, including a generated Rust DER round trip.
- The four pre-existing compiler unused-import warnings remained. The focused positive compiler fixtures had no ASN.1 diagnostics.

### Deviations

Import filtering runs after linking in the validator, once all module headers are available. Both backends then render the materialized imports. Import-only headers remain available through validation and are omitted from generated artifacts when they introduce no concrete declarations.

### Found in review

Compute every filtered import list before updating any module header. The re-export fixture covers a consumer whose name sorts after the intermediate module.
