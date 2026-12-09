---
name: conformance-fixtures
description: How to add, change, regenerate, run and debug the conformance fixtures under spec/conformance/, and the template packages they use. Use when adding or editing a fixture's input.md, case.json or expected.json, when a parse, lint, compose, render or inspect suite fails, when running the oracle, or when a .potx, .dotx, .xltx or other template package has to change.
---

# Conformance fixtures

Layout and rules: `spec/conformance/README.md`. Each fixture is `<suite>/<NNN-name>/` with
`input.md`, `case.json`, `expected.json`, and any asset or template files it uses. Suites: parse,
lint, compose, render and inspect. An `inspect` fixture has no `input.md`; its `case.json` names its
`template`.

## Numbering and the oracle

`0xx` fixtures agree with the prototype (`"oracle": "prototype"`). `1xx` fixtures encode a spec
correction, with a hand-written `expected.json`. They come in two kinds:

- `"corrected"`: the oracle checks that the prototype really gives something different, so CI fails
  if it doesn't;
- `"none"`: the prototype can't produce it, and the oracle skips it.

The prototype emits no IR paths, so a fixture whose only correction is a `path` is `none`.

`node spec/tools/oracle.mjs --write` rewrites `expected.json` for every `prototype` parse, lint and
compose fixture at once. It never writes `corrected`, `none` or render fixtures. Review the diff
against the spec, and revert rewrites unrelated to your change. The oracle needs
`pnpm install && pnpm build`, and `uv`.

## What is compared

- **Diagnostics**, in §11.2 order: `code`, `severity` and `line` always (an absent line must match
  an absent line); `column` and `path` only where the expected diagnostic has them; `message` and
  `hint` never. Put a `column` in an expectation only where the code's registry `position` has one.
- **Inspect** fixtures match the report exactly, except `issues`, which are compared as
  `(code, severity)` in the report's own order.
- **Render** fixtures are rendered twice and must be byte-identical. `spec/tools/render_check.py`
  then projects the file into styles, slides, cells, text and XPath assertions. Only the keys a
  fixture lists under `output` are checked. Paragraphs and texts match as in-order subsequences.

## Template packages

Never hand-make or hand-edit a template package. Edit the generating script, regenerate, and commit
the script with what it generates:

- the packages for `inspect`, and for any other suite that needs one:
  `python3 -I spec/tools/make_templates.py`, which regenerates every one of them at once;
- `house.potx`: `python3 -I crates/compyla-pptx/house/make_house.py`.

A hook refuses direct writes to these files. `make spec` and CI run
`python3 -I spec/tools/check_templates.py`, which regenerates both into a temporary directory and
fails when a committed package differs from what its generator writes (a different zlib's
DEFLATE streams aside), or when a package or font no generator writes is present or named by a
`case.json`.

## Running

Each suite is a single `#[test]` that loops over every fixture directory and reports all failures
by fixture name, so `cargo test` can't select one fixture.

```bash
cargo test -p compyla --test conformance lint_suite   # parse_suite, lint_suite, lint_ir_agrees_with_lint,
                                                      # compose_suite, render_suite, inspect_suite
cargo test -p compyla --test conformance render_suite -- --nocapture   # also prints pending fixtures
```

docx (#16) and pdf (#17) aren't built yet, so `render_suite` reports their fixtures as pending
rather than failing.

## Reproducing one fixture by hand

Run its `input.md` through the CLI with its `case.json` options as `--format`, `--strict` and
`--template <fixture dir>/<file>`. Write the output outside the repo. The CLI resolves assets from
the filesystem, not from the fixture's `assets` list, and fonts from `compyla.lock` and the font
cache (`--lockfile`), not from the fixture's `fonts`.

To print the projection the render suite compares, or to check it against a fixture:

```bash
uv run --no-project --with lxml==6.2.1 --with pypdf==7.3.1 python -I spec/tools/render_check.py project pptx /tmp/out.pptx
uv run --no-project --with lxml==6.2.1 --with pypdf==7.3.1 python -I spec/tools/render_check.py check pptx <expected.json> /tmp/out.pptx
```

## A failing fixture

Fix the code, not the expectation. Change an `expected.json` only when the spec says the
expectation is wrong, and then the spec change comes first (the `spec-change` skill).
