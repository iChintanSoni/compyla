# Intent: Spec and roadmap text that contradicts itself or is stale

Issue: #111

## Problem

The audit of 2026-12-09 (#119) found text that contradicts itself or no longer matches the
repository. The docx and pdf profile work (#105, #106) and the flow composed model (#109) will be
written on top of this text, so they would inherit the contradictions.

1. **Which side wins.** `docs/markdown-spec.md` §0.1 says "where this document and a fixture
   disagree, the fixture wins until the conflict is resolved in the next revision". `CLAUDE.md`
   says the opposite ("the spec decides which side is wrong"), and so does the spec-first rule D16.
   Someone who finds a disagreement gets two answers.
2. **The render stage.** §11.2 says `render` diagnostics "come from composing and serializing".
   D15, C62, C63 and `CLAUDE.md` put compose in validate, and `font_unresolved` and
   `content_overflow` moved to validate for that reason. §11.2 still says the reverse.
3. **The artifact table in §0.1** lists what the spec is made of, but it leaves out the `inspect`
   suite and `spec/lockfile.schema.json` (C62), both normative.
4. **The roadmap's counts and claims.**
   - Phase A says "C1–C44", "50 codes … 6 operation errors", "44 parse fixtures" and "7 render
     fixtures". The spec is at C64, with 51 codes and 7 operation errors, and the suites hold more
     fixtures. These may be true of the day Phase A closed, but the text doesn't say so.
   - Phase B's exit says the prototype "is no longer needed as the oracle" for parse, lint and
     compose. `make verify` and `ci.yml` still run it over them, and #118 is open to retire it.
   - Phase C lists 6 of the milestone's 23 open issues, although the file's preface says every open
     item is listed by its issue.
   - The preface says the board shows "dates". By choice, no milestone or item has a date, and the
     board still carries unused Start date, Target date and Iteration fields.

## Proposed outcome

- §0.1, §11.2 and `CLAUDE.md` give one answer each: which side wins when spec and fixture disagree,
  and which stage compose diagnostics belong to. Where the spec's meaning changes, a C row records it.
- §0.1's artifact table names every normative artifact under `spec/`.
- Every count and claim in `docs/roadmap.md` is either true today or clearly dated as history.
- Every open Phase C issue appears in the roadmap, or the roadmap no longer claims that it lists
  them all.
- No document mentions dates on the board, and the board has no date or iteration fields.
- `make verify` passes, and `check.mjs` accepts the new C row.

## Affected users and systems

- Anyone who reads the spec to settle a disagreement, and every Claude Code session, which follows
  `CLAUDE.md` and the spec.
- `docs/markdown-spec.md` (§0.1, §11.2, the changes table), `docs/roadmap.md`, `CLAUDE.md`, and
  project board #9's fields.
- No crate, host, fixture, diagnostic code or output changes. This changes text only.

## Constraints

- D16: the spec is the source of truth, written before code. A rule about which side wins can't
  contradict it.
- D15 and C62/C63: compose runs in validate, so `lint` and `convert` share one composed model.
- `spec-change` skill: a change to spec text that changes meaning gets a C row, in the order the
  skill gives.
- The user's decision (recorded in memory): milestones and items carry no dates while the product
  is being built.
- Don't renumber or rewrite earlier C rows: they record what changed at the time.
- The user's decisions (2026-12-10):
  - **The spec wins** when it and a fixture disagree, as D16 and `CLAUDE.md` say; §0.1 changes.
  - **Done phases are dated history**: Phase A's and B's counts stay, marked as true when each
    phase closed.
  - **Phase B's exit stays met**: the roadmap adds that the oracle keeps running as a cross-check
    until #118 retires it.
  - **The milestone is the complete list** of a phase's open work; the roadmap keeps headline items
    and no longer claims to list them all.

## Open questions
