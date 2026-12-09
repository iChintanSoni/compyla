# Intent: Adopt the AI-native SDLC playbook's conventions

Issue: #92

## Problem

Compyla is built almost entirely in Claude Code sessions, but the repository steers those sessions
with one file. `CLAUDE.md` is 234 lines of rules, procedures and reference; nothing enforces any of
it, and nothing tells a review what matters. `.claude/` holds no skills, hooks or agents, and there
is no `REVIEW.md`. The last change (the template text model) needed five rounds of "Fix the …
review" commits.

Anthropic's [AI-native SDLC playbook](https://claude.com/resources/articles/the-ai-native-sdlc-playbook)
describes a set of conventions for exactly this. The project already follows its substance (spec
first, fixtures as the feedback loop, issues and pull requests as the audit trail), but under its
own names and layouts, so the playbook's tooling and guidance don't map onto it directly.

## Proposed outcome

The repository follows the playbook's conventions, with the article's own artifact names and
locations, for every play that has no prerequisite:

- a change carries `intent.md`, `spec.md` and `plan.md`, committed in order;
- `CLAUDE.md` has the article's four sections and a verification block;
- procedures are skills, protected paths are hooks, the final check is a verifier subagent;
- one command verifies a change;
- reviews follow a `REVIEW.md`.

This change is the first to carry the three files.

## Affected users and systems

- The maintainer and every Claude Code session in this repository.
- `CLAUDE.md`, `CONTRIBUTING.md`, the pull request template, and new files under `.claude/`,
  `intent/` and the repository root.
- No crate, host, spec section, fixture or output changes.

## Constraints

- The user's decision: use the same conventions as the article, not a mapping onto existing
  records.
- D16 stands: `docs/markdown-spec.md`, `docs/architecture.md` and `spec/` remain the product's
  source of truth. A per-change `spec.md` must not become a second one.
- Every change still starts from a GitHub issue, tracked on project #9, and arrives by pull request.
- Nothing that `CLAUDE.md` says today may be lost; it may only move.

## Open questions

- Automated review of pull requests in CI needs the Claude GitHub app or an API key in the
  repository's secrets. The maintainer decides; filed separately.
- Continuous evals of the agent configuration need an API budget. The maintainer decides; filed
  separately.
