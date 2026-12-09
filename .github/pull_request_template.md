<!-- Every PR closes an issue. Keep the description to what changed and why; the issue holds the background. -->

Closes #

## What and why

## How it was checked

<!-- Tests added or changed, fixtures, and anything checked by hand (e.g. opened in PowerPoint). -->

## Checklist

- [ ] Linked issue above (`Closes #…`); labels and milestone set on it
- [ ] `intent/<issue>-<slug>/`: `intent.md`, `spec.md` and `plan.md` committed, and `plan.md` matches the diff — or N/A (chore, dependency bump, review fixes)
- [ ] Tests: unit or integration tests, and conformance fixtures for new behavior
- [ ] Ran locally: `make verify` (fmt, clippy, the fuzz crate, cargo-deny, tests, `check.mjs --schemas`, `check_templates.py`, the oracle), ending with `verify: ok`
- [ ] Spec: behavior changes recorded in `docs/markdown-spec.md` with a C-number, registry and fixtures updated — or N/A
- [ ] Output changed? Opened in real viewers (which), no repair prompt, accessibility checked — or N/A
- [ ] Docs: wiki, README, roadmap or milestone updated — or N/A
- [ ] Independent review done against `REVIEW.md`; every finding fixed here or filed as an issue
- [ ] CI green on the final commit
