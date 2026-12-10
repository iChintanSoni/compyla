# REVIEW.md

How a pull request to Compyla is reviewed, by an agent or a person. A review makes three passes and
tags each finding with its pass and its severity. Findings don't approve or block by themselves:
the maintainer merges, and every finding is either fixed in the pull request or filed as an issue.

## Pass 1: Bugs

Logic, edge cases and regressions.

- Wrong output for an input the spec defines: check the diff against the `§` sections and C-rows it
  cites, and against the fixtures.
- Non-determinism (§13): iteration over an unordered map while writing output, IDs not assigned in
  document order, parts not written in a fixed order, anything read from the clock, the
  environment or the platform.
- A diagnostic emitted with the wrong severity, stage or position, or a code that isn't in
  `spec/diagnostics.json` (emitting one panics).
- Content dropped silently: every construct that can't be represented needs a registered
  diagnostic and a defined fallback (§11.1).
- `lint` and `convert` disagreeing: a placement, inference or fit decision made in a renderer
  instead of compose (D15).

## Pass 2: Security

Compyla reads untrusted markdown, templates, fonts and images (§12).

- A reader that trusts a declared size instead of enforcing its limit on the actual bytes;
  inflation that doesn't stop at the limit (§12.1).
- A panic, a quadratic path or unbounded memory reachable from input. Each one fixed needs a
  regression in `crates/compyla/tests/hostile.rs`.
- Text that can escape into XML, a formula, a relationship target or a part name.
- Template content that should be refused or removed and isn't: macros, encryption, DTDs, unsafe
  paths, external relationships other than hyperlinks, OLE and ActiveX (§10.4).
- I/O in a core crate (D11): filesystem, network, clock.
- `unsafe`, or a new dependency that brings it in on the input path.

## Pass 3: Compliance

The change matches what was agreed and how the project works.

- The diff does what `intent/<issue>-<slug>/spec.md` requires, each requirement pinned by the
  fixture or test the spec names, and nothing the spec doesn't ask for.
- The diff matches `plan.md`. Where the implementation departed from the plan, `plan.md` changed in
  the same commit.
- Spec first: a behavior change has its text in `docs/markdown-spec.md`, a C-row citing its
  fixtures, and registry and schema entries where affected.
- A test or an `expected.json` edited so a failing check passes, with no spec change that makes the
  new expectation right.
- Layering (D8): a host calling `compyla-core` directly, or doing more than argv, I/O and
  presentation.
- A template package changed without its generating script, or the script without regenerating
  (`make spec` and CI catch the bytes; review checks the script change is intended).
- Work added to `packages/` (the prototype is frozen) other than what the issue calls for.
- A branch not named `<issue>-<slug>` (except Dependabot's), or review fixes amended into earlier
  commits instead of added as "Fix the review of …" commits (CONTRIBUTING.md, "Branches and
  merges").
- `CLAUDE.md`, a skill or a doc the change has made untrue.

## Severity

- **Important:** behavior that breaks or contradicts the spec, output that differs between runs or
  platforms, a hostile-input or data-exposure hole, a broken rule from the Compliance pass.
- **Nit:** everything else: naming, comments, structure, a simpler way to write the same thing.

Report every Important finding. Report at most five nits per review, the five most worth fixing.

## Do not report

- `packages/`, `node_modules/`, `target/` and lockfiles, unless the pull request is about them.
- The contents of generated packages (`*.potx`, `*.dotx`, `*.xltx` and the like): review the
  generating script.
- An `expected.json` that `oracle.mjs --write` rewrote, beyond checking that the rewrite belongs to
  this change.
- What CI already enforces: formatting, clippy warnings, the MSRV, schema validity, the
  cross-references `check.mjs` checks.
- Whether the output opens in PowerPoint, Excel or Word. That item is the maintainer's.

## When a finding repeats

The second time a review flags the same mistake, its correction goes into `CLAUDE.md` under "Things
Claude gets wrong", in the same pull request. A review also flags anything in `CLAUDE.md` that is
out of date.
