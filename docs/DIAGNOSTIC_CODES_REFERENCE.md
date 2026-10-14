# Skadi Diagnostic Codes Reference (v1 Snapshot)

Date: 2026-07-19
Purpose: canonical map of diagnostic codes by pipeline stage and ownership.

## 1. Code Families

- `SC-LEX-*` — lexer diagnostics (`src/lexer/*`)
- `SC-PARSE-*` — parser diagnostics (`src/parser/*`)
- `SC-SEM-*` — semantic diagnostics (`src/semantic_analysis.rs`)
- `SC-MOD-*` — module/import pipeline diagnostics (`tools/skadi-cli/src/pipeline.rs`)
- `SC-CGEN-*` — native C compile/link diagnostics (`tools/skadi-cli/src/pipeline.rs`)

Wrapper/stage codes used by CLI pipeline:
- `SC-LEX-000` — lex stage wrapper in `compile_to_c`
- `SC-PARSE-000` — parse stage wrapper in `compile_to_c`
- `SC-SEM-000` — semantic stage wrapper in `compile_to_c`

## 2. Parser Codes (`SC-PARSE-*`)

### Entry / wrapper
- `SC-PARSE-001` unexpected token at statement start
- `SC-PARSE-002` failed to parse statement at token index
- `SC-PARSE-003` statement parser returned error wrapper

### Statement parser ranges
- `SC-PARSE-101..120` block/function/loop/when structure errors
- `SC-PARSE-121..128` if/while/loop/return structure errors
- `SC-PARSE-129..136` assignment and danger-call/on-error shape errors
- `SC-PARSE-137..148` declarations (`new/label/struct/on`) shape errors
- `SC-PARSE-149..152` `iterate ... as ...` alias syntax errors
- `SC-PARSE-153..157` struct-method signature/body shape errors
- `SC-PARSE-161..162` `local` prefix declaration contract errors

### Expression parser ranges
- `SC-PARSE-201..226` expression grammar errors
  - grouped expr / call args / list literal / index / struct literal issues
  - `SC-PARSE-216` invalid, fractional or overflowing Duration literal
  - `SC-PARSE-219` invalid, fractional, unsupported or overflowing ByteSize literal
  - `SC-PARSE-220` invalid, unsupported or non-finite Angle literal
  - `SC-PARSE-221` invalid, empty, multi-character, unsupported escape or non-ASCII Char literal
  - `SC-PARSE-222` timed Task wait missing its Duration expression
  - `SC-PARSE-225` invalid radix or decimal integer literal
- `SC-PARSE-226` invalid or non-finite floating-point literal (source parsing
  preserves finite `f64`; a `Float/f32` range mismatch is `SC-SEM-020`)
- `SC-PARSE-227` missing `external` prefix at the external-declaration parser entry
- `SC-PARSE-228` external parameter has no explicit type
- `SC-PARSE-229` external declaration has a body or trailing syntax after its signature
- `SC-PARSE-230` `external` prefixes an unsupported declaration kind
- `SC-PARSE-231` `external struct` contains a method instead of a pure field layout
- `SC-PARSE-232` `external resource` is missing a valid type name
- `SC-PARSE-233` `external resource` has trailing syntax after its type name
- `SC-PARSE-234` fallible declaration is missing `{` after `on error`

## 3. Semantic Codes (`SC-SEM-*`)

- `SC-SEM-010` redeclaration in same scope
- `SC-SEM-011` invalid self-referential initialization
- `SC-SEM-012` use-before-definition
- `SC-SEM-020` type mismatch / invalid operand context
- `SC-SEM-030` unknown function
- `SC-SEM-031` argument count mismatch
- `SC-SEM-032` argument type mismatch
- `SC-SEM-033` builtin argument contract mismatch
- `SC-SEM-040` invalid semantic context
- `SC-SEM-050` return-path/return-form rule
- `SC-SEM-051` `ErrorCode` contract rule
- `SC-SEM-060` Memory usage and placement rule
- `SC-SEM-061` Memory lifetime and escape rule
- `SC-SEM-062` Memory capability/storage rule
- `SC-SEM-070` Task lifecycle and context rule
- `SC-SEM-071` Task capability/boundary rule
- `SC-SEM-080` Channel ownership/message rule
- `SC-SEM-900` internal semantic consistency error

### Runtime codes

- `SC-RT-301..304` Task allocation/start/join/stop synchronization failures
- `SC-RT-305` Task completion/deadline synchronization failure
- `SC-RT-306` unhandled task wait timeout in Unicode lowering
- `SC-RT-307` unhandled worker failure observed after join; timed wait handler is timeout-only
- `SC-RT-311..313` Channel allocation/capacity/synchronization failures
- `SC-RT-314` unhandled closed Channel operation
- `SC-RT-315` unhandled cancelled blocking Channel operation
- `SC-RT-340` dynamic bit index or shift count outside the fixed-width value

### Analysis codes

- `SC-AN-101` potentially blocking `Channel.send`
- `SC-AN-102` potentially blocking `Channel.receive`
- `SC-AN-103` Duration-bounded `Channel.send_for`
- `SC-AN-104` Duration-bounded `Channel.receive_for`
- `SC-AN-201` `when` without an explicit `else` path
- `SC-AN-301..304` resource create/borrow/move/close lifecycle facts
- `SC-AN-311..313` Task start/stop/wait lifecycle facts
- `SC-AN-314` Duration-bounded Task wait with conditional handle consumption
- `SC-AN-321..322` Memory create/clear lifecycle facts
- `SC-AN-401` read-only List parameter: consider view at the declaration and ordinary call sites; keep intentional independent snapshots
- `SC-RT-320` monotonic clock or blocking sleep runtime failure

## 4. Module / CLI Pipeline Codes

- `SC-MOD-001`
  - stage: `skadi` import/merge pipeline
  - meaning: path-import contract violation or import graph failure
  - includes: unsupported unquoted import, invalid alias, missing import file, cyclic import
- `SC-MOD-002`
  - stage: `skadi` import/merge pipeline
  - meaning: deterministic public symbol collision across imported modules
  - includes: same public `fn/struct/label` name declared in multiple imported modules
- `SC-MOD-003`
  - stage: `skadi` import/merge pipeline
  - meaning: direct-import-only visibility violation at entry file
  - includes: entry file calling symbol available only through transitive import chain
- `SC-MOD-004`
  - stage: `skadi` local package resolver
  - meaning: unknown package dependency, invalid package path, or package-root escape
  - contract: package imports use `import "dependency/path/file.skd"`, where the
    dependency is declared as a local path in `[dependencies]`

- `SC-CGEN-001`
  - stage: native C compiler invocation after transpilation
  - meaning: all compiler attempts failed
  - contract: message includes target and attempts matrix (`- <compiler>: <detail>`)
- `SC-CG-302`
  - stage: target-aware frontend/codegen validation
  - meaning: an `Int` literal does not fit `[numeric] int`
  - hint: use an explicit fixed-width type or widen the project `Int`
- `SC-CG-303`
  - stage: target-aware frontend/codegen validation
  - meaning: the language form has no backend/capability on the selected target
  - hint: use a supported API, a declared native platform adapter, or another target
- `SC-RT-350`
  - stage: generated numeric runtime
  - meaning: checked integer arithmetic detected overflow, division/remainder by
    zero, invalid negation, or a negative integer exponent
  - contract: execution terminates instead of reaching C undefined behavior

- `SC-RT-352`
  - stage: generated Symbol runtime
  - meaning: a native value violates the Unicode scalar invariant during Symbol output
  - contract: execution terminates before emitting invalid UTF-8
- `SC-RT-353`
  - stage: generated Symbol List runtime
  - meaning: a read index is negative or outside the list length
  - contract: execution terminates instead of returning a NUL/default sentinel;
    signed and unsigned diagnostics preserve the original index domain

## 5. Output Format Contract

Canonical formatting is defined in [Diagnostics Style Guide](diagnostics-style.md):

`<Kind> error at line <L>, col <C>[, index <I>]: [<CODE>] <message>`

For module/codegen pipeline codes, location may be absent and message is still required to include code and actionable hint.

For CLI pipeline wrappers, normalized prefix is:
- `[<CODE>] stage=<stage-name>: <details>`
- followed by `hint: <actionable next step>`

## 6. Ownership and Change Policy

1. New diagnostic code must be added here and in stage-local tests.
2. Reusing an existing code for a different semantic meaning is not allowed.
3. Parser/semantic/module/codegen tests must assert code presence for stable failure contracts.
