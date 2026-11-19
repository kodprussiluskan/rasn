# 05 Verify wire behavior and document the feature

Verify generated bindings using released rasn and the sibling runtime. Record codec behavior, public defaults, and use of the array option.

- **Asked for (user, 2026-11-19).** Plan the cross-repository, cross-codec verification and documentation in the proposal.
- **Assumed.** Keep the existing runtime encoder and allocating decoder. Test AVN with integers because the proposal observed the same Boolean decode failure in both representations. Use explicit local Cargo dependency paths for the integration fixture.
- **Out of scope.** AVN Boolean decoder changes, performance claims and release publication.

## Assumptions

- Verify phase 4 is done. Record `rustc --version`, `rustup target list --installed`, both revisions and working tree states. Capture `cargo tree --locked -p rasn-compiler-tests -i rasn` and the released-runtime test totals and warnings. The compiler tests request `rasn = "0.27"`, while the runtime's optional compiler feature targets the registry package, so verify path identities separately for the local run.
- Run `cargo test --locked --workspace` in the runtime before adding regression coverage and capture baseline totals and warnings. Review the proposal's byte vectors and distinguish runtime coverage from previously untested generated output.
- Confirm availability of a TypeScript compiler and `wasm32-unknown-unknown`. Record the TypeScript tool version. The planning environment had Node but no `tsc` on PATH.

## Implementation plan

1. Extend the compiler fixture to compile identical ASN.1 schemas with explicit default and opt-in backends in separate Rust namespaces. Use common expected value shapes and assert both Rust type and wire output. Include a direct ASN.1 declaration matching each specialized form. Keep released-runtime fixtures in the compiler test crate.
2. Use a scratch Cargo project with build dependencies pointing to the local compiler checkout and runtime dependencies pointing to the sibling checkout. Reuse the same fixture sources and test cases. Alternatively use the same compiler test crate through an isolated checkout and change only its direct rasn dependency for the local test. A registry patch must match the required version, so use an explicit path dependency for the local `0.30` checkout in the scratch harness or isolated manifest. Check `cargo metadata --format-version 1` or `cargo tree` confirms the actual source of the runtime under test. Keep production manifests and lockfiles free of local paths.
3. Add focused runtime regression coverage in `tests/fixed_arrays.rs` for direct arrays, tagged optional arrays, and invalid lengths. Keep trait implementations in `src/types.rs`, `src/enc.rs` and `src/de.rs` as the code paths under test. If equivalence fails, isolate whether compiler metadata, macro constraint forwarding or runtime collection behavior is responsible before changing production code.
4. Document the Rust backend opt-in in the compiler API and user-facing generation docs. Show named wrapper, inline array and default-vector examples, eligibility and recursive vector fallback, portable count bound, storage compatibility, and temporary allocation on decode. State the initial set of supported parameters and diagnostic policy.

## Test plan

The wire contract pays attention to determinant, quantity and tag behavior. [X.691 §20](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.691-202102-I%21%21PDF-E&lang=e&type=items#page=28) · [X.696 §17](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.696-202102-I%21%21PDF-E&lang=e&type=items)

| Test | Input | Expected | Rules out |
| --- | --- | --- | --- |
| `generated_arrays_match_vectors_on_binary_codecs` | Named size-3 Boolean values `[true, false, true]` from the shared direct and imported schemas, with matching ASN.1 identifiers | BER, CER, DER, APER, UPER, OER and COER bytes match across representations; both directions cross-decode; PER emits `a0`, OER/COER emits `01 03 ff 00 ff` | Changed sequence tags, missing schema constraint or lost OER quantity |
| `keeps_per_cursor_at_boundaries` | Sizes 0, 1, 65,535 and 65,536 in a record with a trailing constrained integer set to 5, using compact Boolean elements | Encodings match vectors and both directions recover every item and the trailing 5 for APER and UPER | Wrong length determinant, alignment or fragmentation |
| `matches_text_codecs` | Representative Boolean collections in JER/XER, integer collection `[1, 2, 3]` in AVN; identical identifiers | Equal encodings and cross-decode values in both directions | Changed element names or text framing |
| `rejects_wrong_counts` | Two- and four-item encodings for a size-3 target in BER, DER, COER and JER | Decode returns an error for both lengths. PER assertions use the trailing-field fixture because size-3 PER payloads may lack a count on the wire | Silent truncation or zero filling |
| `handles_tagged_optional_and_non_copy_elements` | Implicitly tagged `Option<[bool; 3]>` absent and present; size-3 UTF8String collection | DER, APER, UPER, COER and JER round-trip the option. Non-Copy elements decode and match the constrained vector form | Lost field tag, absent handling or Copy-only decoding |
| `keeps_extensible_root_on_vector_path` | `SEQUENCE SIZE (3, ...) OF BOOLEAN` with 3 and 4 items | Vector storage even with opt-in; root and extension values round-trip with their respective PER extension bits | Conflating an extensible root with a closed singleton |

## Verification

- In both workspaces run `cargo test --locked --workspace`. Run the compiler's array fixture against the released runtime and the scratch fixture against the local runtime with `cargo test --manifest-path "$ARRAY_FIXTURE_DIR/Cargo.toml"`. Expected exit 0 for both binaries and dependency trees pointing to the intended runtime in each run.
- Run `cargo check --manifest-path "$ARRAY_FIXTURE_DIR/Cargo.toml" --target wasm32-unknown-unknown --lib` on a representative generated library containing the size-65,536 declaration. Expected exit 0 with no host-width assumptions in type generation. Run toolchain checks for both the compiler's supported MSRV and the current runtime toolchain on the fixtures they support.
- Run `tsc --strict --noEmit "$ARRAY_FIXTURE_DIR/parameterized-imports.ts"` on the generated imports fixture with its ordinary dependencies included. Expected exit 0 and no abstract-template dependency in the emitted source. Record source assertions from phase 1 separately if `tsc` is temporarily unavailable.
- Run `cargo fmt --all -- --check` in both workspaces, or verify touched Rust files with rustfmt if unrelated drift exists. Review both diffs and snapshots. Expected only planned changes, with default public storage unchanged and array documentation matching the implemented API.

## Verification results

### Assumptions

The final compiler was `rasn-compiler@0bfa1bd`. Cargo identified released `rasn 0.27.0` and the path-based runtime `rasn 0.30.0` in their respective fixtures. Verification used Rust 1.100.0, Rust 1.82.0 for the compiler library MSRV, and TypeScript 5.9.3. The `wasm32-unknown-unknown` target was installed.

### Verification

- `cargo test --offline --locked --workspace --no-fail-fast` passed 388 compiler tests, with 17 ignored. `cargo test --offline --locked --workspace` passed 672 runtime tests, including four direct array regressions.
- The generated compiler integration passed five tests each against released and local rasn. Exact binary and text bytes matched across array and vector storage, and both bindings cross-decoded. The 65,536-element PER fixture recovered the trailing field. Named values, defaults, hand-written tagged optional arrays and non-Copy elements round-tripped.
- The compiler CLI built with `--features cli`. Both the compiler and the local generated library passed `cargo check --target wasm32-unknown-unknown`. The compiler library passed `cargo +1.82.0 check --offline --locked -p rasn-compiler`.
- The CLI generated TypeScript with the materialized ordinary import, and TypeScript 5.9.3 accepted it with `--strict --noEmit`. The output had no abstract template import.
- Workspace-wide rustfmt checks reported formatting differences in both repositories. The new runtime test passed a targeted rustfmt check and both change sets passed Git whitespace checks. The compiler's four existing unused-import warnings and the runtime dependency future-compatibility warning remained.

### Deviations

The released runtime returns `Incomplete { needed: Size(1) }` for the four-element extensible vector under APER and UPER. The release fixture confirmed the same bytes and failure in both compiler modes. The local runtime round-trips the root and extension values, with the expected extension bits, and array mode preserves vector storage for that declaration. AVN coverage uses integers, as planned.

The compiler API documentation landed in phase 4 with the option. The local runtime regression tests and this execution record close phase 5. Runtime encoding and decoding continue through the existing collection implementations.
