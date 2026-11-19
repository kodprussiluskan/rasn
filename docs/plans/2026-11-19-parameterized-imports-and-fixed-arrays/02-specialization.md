# 02 Specialize in the correct ASN.1 environments

The linker should produce a concrete type whose template body, supplied actuals, and use-site refinements retain their ASN.1 meanings. Failed instances should produce actionable diagnostics through string compilation and `asn1!`.

- **Asked for (user, 2026-11-19).** Plan the specialization and diagnostic behavior described in the proposal.
- **Assumed.** Support type and governed value parameters plus existing working object-set forms. Diagnose unsupported kinds and recursive template expansion, including non-repeating cycles. Keep ordinary recursion working. Preserve partial output for independent valid definitions.
- **Out of scope.** New parameter kinds, template instance caching and legal recursive template materialization.

## Assumptions

- Verify phase 1 is done. Run `cargo test --locked -p rasn-compiler-tests --test parameterization --test parameterized_imports` from the compiler root. Record test and warning counts and generated output for the named-count, tag-loss and use-site-size probes in the proposal.
- Read `validator/linking/mod.rs::resolve_parameters`, the `Scope` overlay, `validator/mod.rs::link`, and `rasn-compiler-derive/src/lib.rs`. Confirm where type, value, table, tag and diagnostic information survives. [X.683 §§8–9](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.683-202102-I%21%21PDF-E&lang=e&type=items#page=11) · [X.680 §31](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.680-202102-I%21%21PDF-E&lang=e&type=items)

## Implementation plan

1. Validate exact arity and match actuals to formal kind and governor before modifying the body. Where actual grammar is ambiguous, use the formal and the relevant environment to interpret it. Resolve governor aliases and check supported value constraint membership. Replace the information-object panic with a structured linker diagnostic. Keep the existing supported object-set cases and table replacements.
2. Resolve actual dependencies in the caller's scope, including forwarded formals and value-alias chains, using on-demand resolution where declaration ordering currently leaves values unlinked. Keep separate caller and definition origins for references until resolved. Bind formals as an overlay while ordinary body references resolve in the template's module. Preserve the identity of surviving type, value/default and supported object-set dependencies. Render surviving references in Rust and TypeScript through their actual owner, even when private to the template in ASN.1. Check accessibility and name collisions in generated bindings.
3. Preserve the template's tag, tags on actuals, tags around dummy types and the consumer's outer tag as distinct operations. Resolve defaults in each tag's own environment and retain all effective layers through existing tagged wrappers when code generation needs them. Link use-site subtype constraints in the caller and combine them with the expanded body's constraints. Carry member or CHOICE constraints through the relevant existing traversal.
4. Use the same path for nested instances and detect re-entry into an active template by declaration identity under the chosen recursion policy. Track value-alias traversal separately so a value cycle can be diagnosed independently. Link transactionally and record failed materializations before batch generation. Suppress emitted declarations that require failed instances, transitively, while retaining unrelated output.
5. Keep the specialization error category through validation as private compiler metadata. Preserve the existing public error enum and result structs. Share the compilation pipeline between the current string API, which reports these errors alongside partial output, and an additive strict entry point for the proc macro, which fails on specialization errors. In the proc macro turn those diagnostics and fatal compiler errors into `syn::Error::to_compile_error` on the input literal. Preserve existing treatment of unrelated warnings.

## Test plan

Extend the phase 1 public fixtures. Use focused linker assertions for diagnostics and generated code for semantics and encoding.

| Test | Input | Expected | Rules out |
| --- | --- | --- | --- |
| `uses_caller_actuals_and_template_references` | Both modules define `count` and `Flag`. Template's count is 7 and Flag is INTEGER; caller's count aliases 3 and Flag is BOOLEAN. Template uses its own Flag and default count in one field, plus `Fixed{count, Flag}` using caller actuals in another type | Body-owned field resolves to the template type and default 7; specialized collection holds caller Flag and size 3 in either module and declaration order | Blended scopes or value-link ordering |
| `forwards_actuals_across_templates` | `Outer{INTEGER:n,T}` calls `Inner{n,T}`; consumer passes 1 and 3 in separate instantiations with `BOOLEAN` | The two concrete layouts have sizes 1 and 3 | Lost overlay or cross-instance state |
| `preserves_tags_across_environments` | A `[5] EXPLICIT` template, a `[2]` tagged actual inside an IMPLICIT TAGS caller, and a `[6] EXPLICIT` use-site tag; separate AUTOMATIC TAGS dummy-component example as in X.683 §9.8 | DER bytes equal direct declarations spelling out each effective tag; optional and CHOICE operands remain decodable | Tag loss, wrong default environment or implicit automatic dummy tagging |
| `keeps_use_site_constraint` | Range template `SIZE (1..4)` specialized under `(SIZE (3))` | Effective closed size 3; APER and UPER bytes match direct size-3 declaration and its trailing field | Dropped subtype constraints |
| `validates_arity_kind_and_governor` | Give one and three actuals to a two-formal template; use `BOOLEAN` for an integer formal, `4` for `INTEGER (0..3):n`, and an information-object actual in an unsupported form | Diagnostic identifies the instance, argument or expected/actual counts as appropriate. No panic or body for any invalid instance | Truncating actuals, governor bypass or panic |
| `reports_cycles_and_keeps_independent_output` | A template calls itself with a changed actual and a second fixture uses mutual recursion. Each includes a dependent alias and an independent Boolean | Cycle diagnostic, failed instance and alias omitted, independent Boolean emitted | Unbounded expansion or broken partial Rust |
| `macro_surfaces_specialization_error` | `asn1!` input contains an invalid governed value and an otherwise valid Boolean; a positive fixture uses the shared import example | Negative fixture fails with the specialization message at the literal; positive fixture compiles with vector storage | Silently ignoring warnings or panicking at the public boundary |

## Verification

- Run `cargo test --locked -p rasn-compiler validator` and `cargo test --locked -p rasn-compiler-tests --test parameterization --test parameterized_imports`. Expected exit 0. Existing object-set test output should stay stable unless a corrected reference requires a reviewed change.
- Add the macro positive and compile-failure cases to the focused integration test target or existing compiler fixture harness, and include them in `cargo test --locked --workspace`. Expected exit 0, with the expected failure asserted by the harness and no generated invalid body in the library fixture.
- Compile and encode the shared fixture in vector mode through the public compiler API. Both concrete instances must compile and match their corresponding direct schemas, with no compiler warnings.

## Verification results

### Assumptions

Phase 1 was committed as `b87d892`. Baseline generated output reproduced caller count resolution, arity, and enclosing-size failures. Stock rustfmt kept unrelated snapshot formatting stable.

### Verification

- The compiler's focused tests passed with 9 specialization cases, 6 imported-template cases, 3 existing parameterization cases, and 2 validator tests. Both directions between automatic and explicit tagging environments and three nested tag layers were checked against concrete DER bytes.
- The compiler workspace passed 378 tests, with 17 ignored, during phase 2. The focused suites were rerun after factoring the specialization code into a dedicated module.
- A separate failing Cargo fixture confirmed that `asn1!` emits a diagnostic on its literal for `Bad ::= Fixed{4}` with governor `INTEGER (0..3)`. Existing object-set generation remained covered by its snapshot fixture.

### Deviations

Tagged actuals have a distinct public intermediate `Parameter` variant. The strict string entry point shares the compiler pipeline with partial output. Tag layers and tag environments that cannot be expressed inline use generated helper types. The snapshot with a CHOICE dummy now shows its explicit context tag.

### Found in review

Resolve finite nested actuals before adding the surrounding template to the active expansion stack. Suppress imports of known failed materializations when generating partial output.

### Known limits

The module resolver follows name-based imports and re-exports. Broader module identity selection and general parameter coverage are outside the initial implementation.
