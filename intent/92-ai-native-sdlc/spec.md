# Spec: Adopt the AI-native SDLC playbook's conventions

Issue: #92 · Intent: [intent.md](intent.md)

## Requirements

- **R1 (Plan, Design, Build artifacts).** `intent/<issue>-<slug>/` holds `intent.md`, `spec.md` and
  `plan.md`. `intent/templates/` holds a template for each: `intent.md` with the article's five
  headings (Problem, Proposed outcome, Affected users and systems, Constraints, Open questions) and
  `plan.md` with its four (Files that change, Order of work, Risks, Proof). `intent/README.md`
  states the layout, the stages and which record holds what.
- **R2 (skills that write them).** `.claude/skills/write-intent/` and `.claude/skills/write-spec/`
  produce the first two files. `write-spec` requires areas of concern to be flagged. `plan.md` comes
  from plan mode.
- **R3 (CLAUDE.md).** The root `CLAUDE.md` has the sections Commands, Conventions, Architecture and
  Things Claude gets wrong, and a verification block that names each check's healthy output and
  says to fix the code, not the test.
- **R4 (skills as institutional knowledge).** The spec-first change order and the conformance
  fixture rules are skills: `.claude/skills/spec-change/` and `.claude/skills/conformance-fixtures/`.
- **R5 (build-time hooks).** `.claude/settings.json`, checked in, runs:
  - before `Edit`, `Write` and `NotebookEdit`: a hook that refuses a template or document package
    and asks before a file under `packages/`;
  - after `Edit` and `Write`: a hook that formats the Rust file just written.

  Each refusal says why and what to do instead.
- **R6 (verifier).** `.claude/agents/verifier.md` defines a subagent limited to `Bash` and `Read`
  that runs the CLI on the changed behavior and two neighboring flows, and reports without fixing.
- **R7 (one command).** `make verify` runs lint, test, spec and oracle and exits non-zero when any
  fails.
- **R8 (review).** `REVIEW.md` at the root defines the Bugs, Security and Compliance passes,
  Important versus Nit, a cap of five nits, and what not to report.
- **R9 (nothing lost).** Every statement in the previous `CLAUDE.md` is still in the repository:
  in the root file, `crates/CLAUDE.md`, a skill, or `REVIEW.md`.
- **R10 (the flow agrees).** `CONTRIBUTING.md` and the pull request template describe the same flow.

## Design

- **The system of record.** The article asks for one per artifact. The issue holds status, labels,
  milestone and the board item. The `intent/` folder holds the content of the change. The product's
  contracts stay where D16 puts them; `spec.md` has a Contract changes section that points at the
  `§` sections, C-rows, codes and fixtures a change touches, and never restates them.
- **Where the files arrive.** In the change's own pull request, as its first commits, because
  `main` accepts changes only through pull requests. The article's "accepted" is the maintainer's
  go-ahead in the session, and the merge records it.
- **The `spec.md` headings are ours.** The article prescribes headings for `intent.md` and
  `plan.md` but not for `spec.md`. Ours are Requirements, Design, Contract changes, Fixtures and
  tests, and Areas of concern (the last is the article's requirement).
- **CLAUDE.md size.** The article says to keep it under a page. Per-crate detail moves to
  `crates/CLAUDE.md`, which Claude Code loads when it works under `crates/`; procedures move to the
  two skills. The root file names each skill and when to load it.
- **`packages/` asks, template packages refuse.** The prototype is frozen but has legitimate
  changes ahead (#78, #27), so the hook asks. A template package is never written by hand, so the
  hook refuses.
- **Formatting uses `rustfmt` on the one file** (and the out-of-line modules it declares), not
  `cargo fmt --all`, so the hook stays fast as the article asks. It covers `crates/` and `hosts/`
  only: `spikes/` isn't rustfmt-clean and CI doesn't format-check it. Heavy checks stay in `make verify`.

## Contract changes

None. No behavior, spec section, code, schema or fixture changes.

## Fixtures and tests

- R5: each hook is run with sample tool input: a path under `packages/` gives `ask`, a `.potx` and
  an upper-case `.PPTX` give `deny`, a file under `crates/` gives no decision, and an unformatted
  Rust file comes back formatted.
- R7: `make verify` passes on the branch.
- R9: the previous `CLAUDE.md` is compared with the new files, section by section.
- No conformance fixture: nothing a fixture can observe changes.

## Areas of concern

- **Skills are advisory.** A session can change a fixture without loading `conformance-fixtures`.
  The root `CLAUDE.md` names the skills, and `REVIEW.md`'s Compliance pass is the backstop. The
  maintainer accepts this, or asks for more hooks.
- **The hooks see only the file tools.** A shell command (`sed -i`, a redirect) that writes under
  `packages/` isn't checked; the generators must write packages through the shell. Review is the
  backstop. A git worktree outside `.claude/worktrees/` isn't recognized either.
- **The hooks need `jq`.** Without it the path hook warns and checks nothing.
- **A project hook doesn't run when Claude Code starts in a subfolder** (the article's own note).
  Start sessions at the repository root.
- **"Things Claude gets wrong" is seeded,** from two corrections the maintainer made and from rules
  the previous `CLAUDE.md` stated as warnings. From here on it grows only by the twice rule.
- **Not adopted here, each for a missing prerequisite:** automated pull request review in CI,
  continuous evals of the agent configuration, and the Maintain loop. Each is filed as an issue.
- **Not applicable to a one-maintainer, pre-release project:** managed settings, production deploy
  gates, Claude Security and Claude Tag.
