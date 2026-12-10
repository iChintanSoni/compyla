# Spec: Spec and roadmap text that contradicts itself or is stale

Issue: #111 · Intent: [intent.md](intent.md)

## Requirements

- **R1.** `docs/markdown-spec.md` §0.1 says that where this document and a fixture disagree, this
  document decides, and the side that is wrong is corrected. No text in `docs/`, `spec/`,
  `CLAUDE.md`, `CONTRIBUTING.md` or `REVIEW.md` says the fixture wins.
- **R2.** §11.2 says `validate` diagnostics come from a profile and from composing (D15), and
  `render` diagnostics from reading a supplied template and serializing. Each code the registry
  marks `"stage": "render"` (`glyph_missing`, `render_failed`, `template_content_removed`) fits that
  description.
- **R3.** §0.1's artifact table names `spec/lockfile.schema.json` and `spec/diagnostics.schema.json`,
  and its conformance row names all five suites: parse, lint, compose, render and inspect.
- **R4.** A new row, C65, in §0.2 records R1 and R2, which change what the spec says. R3 adds no
  meaning, since the artifacts are already specified elsewhere (C50, C62), so it gets no row.
- **R5.** `docs/roadmap.md` says that a done phase is a record of the phase when it closed, so its
  counts aren't kept current. Phase A's and B's counts stay as they are.
- **R6.** Phase B's exit criterion stays met, and says that the prototype oracle keeps running over
  the suites as a cross-check until #118 retires it.
- **R7.** The roadmap's preface says each phase's milestone is the complete list of its open work,
  and the roadmap names the headline items only. It no longer says every open item is listed.
- **R8.** The roadmap doesn't mention dates on the board. Board #9 has no Start date, Target date or
  Iteration field.
- **R9.** `make verify` ends with `verify: ok`.

## Design

Text only. Each requirement lands where the contradiction is:

- R1 and R2 edit `docs/markdown-spec.md` §0.1 and §11.2, and add C65 at the end of the §0.2 table.
  `CLAUDE.md` already says the spec decides and D15 already puts compose in validate, so neither
  changes. D16 says the spec, the registry and the fixtures are together the source of truth. R1
  says how a conflict among them is settled, so D16 needs no amendment.
- R5 to R7 edit `docs/roadmap.md`: one sentence in the preface covers every done phase (R5, R7), and
  one clause in Phase B's exit (R6).
- R8 edits the roadmap's preface and deletes the three board fields with
  `gh project field-delete`, after checking that no item on the board has a value in them.

## Contract changes

- `docs/markdown-spec.md`: §0.1 (which side decides; the artifact table), §11.2 (the stages), and
  C65: "Where this document and a fixture disagree, this document decides, and the wrong side is
  corrected (§0.1). `validate` diagnostics come from profiles and composing, and `render`
  diagnostics from reading templates and serializing (§11.2)". Before: "The fixture won until the
  next revision, though `CLAUDE.md` said the spec decides; §11.2 said render diagnostics come from
  composing, which D15, C62 and C63 had moved to validate". Fixtures: —.
- `spec/diagnostics.json`, the schemas and `docs/architecture.md`: none.

## Fixtures and tests

No fixture changes: no behavior changes. `node spec/tools/check.mjs --schemas` (in `make spec`)
checks that C65 is well formed. R1's "no text says the fixture wins" is checked by a `grep` in the
pull request. R8 is checked with `gh project field-list 9`.

## Areas of concern

- **R1 and conformance.** §0.1 defines conformance as passing every fixture. When the spec decides
  that a fixture is wrong, an implementation that follows the spec fails that fixture until the
  fixture is corrected. That's intended (the fixture gets fixed in the same change, by
  `CLAUDE.md`'s rule), and §0.1 will say so. Settled by the user's decision; no one else needs to
  decide.
- **R8 deletes board fields.** It can't be undone, but the fields are unused, and the deletion
  carries out the user's decision not to have dates. If any item has a value, I'll stop and ask
  before deleting.
