# CLAUDE.md

Compyla converts markdown (CommonMark + GFM + frontmatter + `:::` directives) into docx, pdf, pptx
and xlsx, each written natively. Output must be byte-reproducible.

Three implementations live here:

- **`crates/` + `hosts/`: the Rust implementation (D10).** All new work goes here.
- **`packages/`: the TypeScript prototype**, frozen as the reference and the conformance oracle. It
  gets retired in Phase D. Don't add features to it.
- **`spikes/`: the Phase A toolchain checks** (comrak positions, Typst determinism, napi/PyO3/WASM
  bindings), a separate Cargo workspace excluded from the main one. Any change under `spec/`
  triggers the Toolchain checks workflow.

Current phase and open work: `docs/roadmap.md`; every open item is a GitHub issue. `README.md`,
`docs/cli.md` and `docs/quickstart.md` still describe the prototype (#28).

## Commands

A change is done when all of this passes, and the report of the work pastes the output:

```bash
make verify    # lint, fuzz, deny, test, spec, oracle, in that order; ends with "verify: ok"
```

| Target | Runs | Healthy output |
|--------|------|----------------|
| `make build` | `cargo build --workspace` | `Finished` with no warnings |
| `make lint` | `cargo fmt --all --check`, then clippy with `-D warnings` | no diff, zero warnings (`dbg!` and `todo!` are warnings) |
| `make fuzz` | fmt check and clippy on `crates/compyla-fonts/fuzz`, outside the workspace, `--locked` | no diff, zero warnings |
| `make deny` | `cargo deny check` by `deny.toml` (needs `cargo install cargo-deny --version 0.22.2 --locked`) | `advisories ok, bans ok, licenses ok, sources ok` |
| `make test` | `cargo test --workspace` (the render suite needs `uv` on PATH) | every `test result: ok`; never skip or delete a failing test |
| `make spec` | `node spec/tools/check.mjs --schemas`, then `spec/tools/check_templates.py` | no errors, then `templates: N generated files match` |
| `make oracle` | `node spec/tools/oracle.mjs` (needs `pnpm install && pnpm build`, and `uv`) | no mismatches |

If a test or a fixture fails, fix the code, not the test. If `make deny` fails, don't widen
`deny.toml` to pass: update the crate, or ask, since a new licence or an ignored advisory is a
decision. If `make lint` fails on formatting, run `cargo fmt --all`.

The CLI (`hosts/cli`); write output outside the repo, since `convert` without `-o` writes next to
its input:

```bash
cargo run -p compyla-cli -- --help
cargo run -p compyla-cli -- parse spec/conformance/parse/001-sections/input.md
cargo run -p compyla-cli -- lint examples/deck.md --format pptx [--strict] [--json]
cargo run -p compyla-cli -- convert examples/budget.md --format xlsx -o /tmp/out.xlsx
cargo run -p compyla-cli -- template inspect some.potx
```

Narrower runs: `crates/CLAUDE.md`. One suite or one fixture: the `conformance-fixtures` skill.
Prototype (Node ≥ 26, pnpm 11): `pnpm install`, `pnpm build`, `pnpm test`, `pnpm typecheck`.

## Conventions

- **A feature, a spec change and a bug fix carry `intent.md` → `spec.md` → `plan.md`** in
  `intent/<issue>-<slug>/` (`intent/README.md`); a chore, a dependency bump and review fixes need
  only the issue. Write the files with the `write-intent` and `write-spec` skills and plan mode.
  When the implementation departs from the plan, update `plan.md` in the same commit.
- **Spec first (D16).** The spec is the source of truth, not the code: `docs/markdown-spec.md`
  (`§n`, changes as `Cn` rows), `docs/architecture.md` (`Dn`) and `spec/`. Before changing
  behavior, a diagnostic code or anything under `spec/`, load the `spec-change` skill; before
  touching a fixture or a template package, the `conformance-fixtures` skill. Cite `§`, `C` and `D`
  numbers in doc comments.
- **Determinism (§13):** the same input, template and fonts give the same bytes on every platform.
  Assign IDs in document order, write parts in a fixed order, and don't iterate over unordered maps
  when writing output.
- **Hostile input (§12):** every reader enforces its limits on the actual bytes. Panics, quadratic
  paths and unbounded memory are bugs; add regressions to `crates/compyla/tests/hostile.rs`.
- **Nothing is dropped silently.** Content that can't be represented produces a registered
  diagnostic with a defined fallback (§11.1).
- **Toolchain:** `unsafe_code` is forbidden workspace-wide. MSRV is 1.89 (comrak's minimum),
  checked in CI. Edition is 2024.
- **Workflow:** issue (on project #9, milestones as phases) → branch `<issue>-<slug>` from `main`
  → the intent chain → implement with tests → `make verify` → pull request that closes the issue
  and fills in the template → independent review against `REVIEW.md` → CI green → rebase merge.
  Every review finding is fixed in the pull request, as new "Fix the review of …" commits (never
  amended), or filed as an issue. Nothing moves to the next milestone while one is still open.
  Branch rules: CONTRIBUTING.md, "Branches and merges".
- **`main` is protected by a ruleset:** changes arrive only through pull requests, merged by rebase
  (the only method allowed), so history stays linear. Review threads must be resolved, and
  `Rust result`, `Toolchain result`, `Commit messages` and `test (26)` must pass. The branch must be up to date with
  `main`: when `main` has moved, run `git fetch origin main`, rebase on `origin/main` and push with
  `--force-with-lease --force-if-includes`; never merge `main` in. Commits are signed on the branch
  and land unsigned on `main`, since GitHub can't sign a rebase merge (#130). Never pass
  `--no-gpg-sign` or `-c commit.gpgsign=false`: if signing fails, stop and ask.
- **Commits:** an imperative subject of at most 72 characters, no trailing period; the body says what
  changed and why. `make setup` installs the template and the `commit-msg` hook; CI's "Commit messages"
  job runs the same script.
- **Real viewers:** output that changes must open in PowerPoint, Excel or Word with no repair
  prompt and a clean accessibility check. An agent can't confirm that: say in the pull request what
  output changed, and leave that checklist item for the user.

## Architecture

The pipeline: **parse → IR → validate → compose → serialize**.

The layering is strict (D8): **core crates → the `compyla` facade → hosts**. Hosts (`hosts/cli`,
`hosts/wasm`) handle only argv, I/O and presentation. They call the facade and never
`compyla-core` directly. Core crates do no I/O (D11): bytes arrive through the host's resolvers.

Compose lives in `compyla-core`'s `validate/` (D15). `lint` and `convert` share one composed model
per format, so they can't disagree: placement, inference and fit decisions go in compose, and
renderers only turn them into geometry. What each crate owns: `crates/CLAUDE.md`.

## Things Claude gets wrong

When Claude makes a mistake twice, or a review flags the same thing twice, the correction goes here.

- **Reviewing before the pull request exists.** The order is: open the pull request, review it,
  fix the findings, then wait for CI on the final commit and fix what fails.
- **Finishing with items "left as is".** Every finding, doubt and offer is closed or filed as an
  issue before the next task. When the user is needed, ask then, not in the final summary.
- **Making a template package by hand.** Edit the generating script and regenerate.
- **Emitting a diagnostic code before registering it.** It panics.
- **Editing an expectation to make a failing fixture pass.** The spec decides which side is wrong.
- **Deciding placement or fit in a renderer.** It belongs in compose.
- **Selecting one fixture with `cargo test`.** Each suite is a single test over every fixture.
- **Leaving converted files in the repo.** Pass `-o` with a path outside it.
