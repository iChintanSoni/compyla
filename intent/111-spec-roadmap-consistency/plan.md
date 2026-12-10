# Plan: Spec and roadmap text that contradicts itself or is stale

Issue: #111 · Spec: [spec.md](spec.md)

## Context

The 2026-12-09 audit (#119, step 3) found spec and roadmap text that contradicts itself or is out
of date. The user's decisions are recorded in `intent.md`. The change edits text only, plus three
unused fields on board #9. No code, fixture or registry changes.

## Files that change

- `intent/111-spec-roadmap-consistency/plan.md`: this plan, committed first.
- `docs/markdown-spec.md`:
  - §0.1 (line 24): replace "the fixture wins until the conflict is resolved in the next revision"
    with: this document decides, and the side that is wrong (a fixture, or this text) is corrected
    in the same change, with a C row where meaning changes. Until then, an implementation that
    follows this document may fail that fixture. *(C65)*
  - §0.1 artifact table: add `spec/diagnostics.schema.json` (the registry's own format) and
    `spec/lockfile.schema.json` (the CLI's font lockfile, §10.3, C62). The conformance row's "parse,
    lint, compose and render" becomes "parse, lint, compose, render and inspect".
  - §11.2 (line 1632): "`validate` diagnostics come from a profile and from composing (D15).
    `render` diagnostics come from reading a supplied template and serializing." *(C65)*
  - §0.2 table: append the C65 row as worded in spec.md, with Fixtures "—". `check.mjs` matches
    rows with `/^\| (C\d+) \|.*\| ([^|]*) \|$/`, so the row stays on one line.
- `docs/roadmap.md`:
  - Preface (lines 7–11): "shows status and size". Each phase's milestone is the complete list of
    its open work; the phases below name the headline items by issue. A done phase is a record of
    the phase when it closed, and its counts aren't kept current.
  - Phase B's exit (line 121): add that the prototype oracle keeps running over the suites as a
    cross-check until #118 retires it (Phase D).
- `spec/conformance/README.md`: the oracle runs as a cross-check until #118 (Phase D), and the
  suite is "executable expectations" (§0.1), not "the definition" of behavior. *(Review of #151)*
- `spec/README.md`: its artifact table, a second copy of §0.1's, gains `diagnostics.schema.json`, and
  the conformance row uses §0.1's wording. *(Review of #151)*
- Board #9: delete the Start date, Target date and Iteration fields
  (`gh project field-delete --id <field-id>`). Checked read-only: no item has a value in any of
  them.

## Order of work

1. Commit `plan.md`.
2. Spec text: §0.1, the artifact table, §11.2, then the C65 row. One commit.
3. Roadmap edits. One commit.
4. Delete the three board fields, then confirm with `gh project field-list 9`.
5. `make verify`. Open the pull request that closes #111, review it against `REVIEW.md`, fix the
   findings, wait for CI, then merge by rebase.

## Risks

- **The C65 row's format.** A row that breaks the table makes `check.mjs` miss it. `make spec`
  prints the number of changes, which should go up by one (64 → 65).
- **Field deletion can't be undone.** The fields are empty, so nothing is lost. The fields could be
  recreated if dates are ever wanted.
- Rejected: rewriting Phase A's and B's counts (the user's decision), and amending D16 (R1 settles
  conflicts within D16's sources; it doesn't change what they are).

## Proof

- `grep -rn -i "fixture wins" docs spec CLAUDE.md CONTRIBUTING.md REVIEW.md` prints nothing.
- `node spec/tools/check.mjs --schemas` reports 65 changes and no errors.
- `gh project field-list 9 --owner iChintanSoni` lists no Start date, Target date or Iteration.
- `make verify` ends with `verify: ok`.
- Nothing a real viewer needs to check: no output changes.
