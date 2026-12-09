---
name: spec-change
description: The required order for any change to Compyla's behavior, which is spec text, registry and schemas, fixtures, a C-numbered row, then code. Use before changing what parse, lint, compose, convert or inspect produce, before adding or changing a diagnostic code, and before editing docs/markdown-spec.md, spec/diagnostics.json or a schema under spec/.
---

# Change behavior spec first

The spec is the source of truth, not the code (D16). It consists of:

- `docs/markdown-spec.md`: the dialect, the IR mapping, the four format profiles, operations,
  diagnostics, limits and determinism. Sections are cited as `§n`. While 0.2 is in draft, each
  change is a numbered row (`Cn`) in its change table, §0.2.
- `docs/architecture.md`: the decisions, numbered `Dn`.
- `spec/`: `ir.schema.json`, `diagnostics.json` (the registry of every diagnostic code), the other
  schemas, and `spec/conformance/` (fixtures that define correct behavior).

## The order

1. **The spec text**, and the registry and schemas where affected. A new code must also appear as
   `` `code` `` in markdown-spec.md.
2. **Fixtures.** Each `case.json`'s `spec` list names existing sections or C-numbers. See the
   `conformance-fixtures` skill.
3. **A C-numbered row** in the change table, whose Fixtures column cites those fixtures as
   `suite/NNN`.
4. **Code.** Cite the `§`, `C` and `D` numbers in doc comments, as the code does throughout.

A behavior change without a fixture isn't done.

## Diagnostics

- `crates/compyla-core/src/diagnostic.rs` compiles in `spec/diagnostics.json` with `include_str!`.
  Emitting a code that isn't in the registry panics, so register a new code before using it.
- Nothing is dropped silently. Content that can't be represented produces a registered diagnostic.
  An error means no safe output is possible; everything else is a warning with a defined fallback.
- Register a warning as advisory (`strictPromotable: false`) only if the output stays faithful to
  the input. Every other warning is strict-promotable, and `--strict` makes it an error (§11.1).

## Check the cross-references

```bash
node spec/tools/check.mjs --schemas
```

It checks the codes mentioned in markdown-spec.md, `case.json` references, and cited parse, lint,
compose and render fixtures, and validates against the JSON Schemas. It doesn't check inspect
citations, or the numbers inside a range, so check those by eye.

Any change under `spec/` also triggers the Toolchain checks workflow, whose check 1 reproduces every
parse fixture's positions, raw text, links and positional diagnostics independently. After adding or changing a parse fixture:

```bash
(cd spikes && cargo run --release -p comrak-positions)
```
