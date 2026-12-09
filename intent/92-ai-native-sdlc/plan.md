# Plan: Adopt the AI-native SDLC playbook's conventions

Issue: #92 · Spec: [spec.md](spec.md)

## Files that change

| File | Change |
|------|--------|
| `intent/README.md` | New: layout, stages, which record holds what |
| `intent/templates/{intent,spec,plan}.md` | New: the three templates |
| `intent/92-ai-native-sdlc/{intent,spec,plan}.md` | New: this change's own chain |
| `.claude/skills/write-intent/SKILL.md`, `write-spec/SKILL.md` | New: write the first two artifacts |
| `.claude/skills/spec-change/SKILL.md` | New: the spec-first order, moved from `CLAUDE.md` |
| `.claude/skills/conformance-fixtures/SKILL.md` | New: the fixture rules, moved from `CLAUDE.md` |
| `.claude/settings.json` | New: registers the two hooks |
| `.claude/hooks/protect-paths.sh`, `format-rust.sh` | New: the hooks |
| `.claude/agents/verifier.md` | New: the verifier subagent |
| `Makefile` | New: `build`, `lint`, `test`, `spec`, `oracle`, `verify` |
| `REVIEW.md` | New: the three passes, severity, exclusions |
| `CLAUDE.md` | Rewritten into the four sections |
| `crates/CLAUDE.md` | New: per-crate architecture and narrower runs, moved from `CLAUDE.md` |
| `CONTRIBUTING.md`, `.github/pull_request_template.md` | The flow and the checklist name the chain, `make verify` and `REVIEW.md` |

## Order of work

1. The issue and the branch.
2. `intent/`: README, templates, and this change's three files.
3. Skills, hooks and settings, the verifier.
4. `Makefile` and `REVIEW.md`.
5. `CLAUDE.md` and `crates/CLAUDE.md`, then the comparison with the previous file (R9).
6. `CONTRIBUTING.md` and the pull request template.
7. Hook tests and `make verify`.
8. Follow-up issues for what isn't adopted here.

This change wrote its three files alongside the work rather than before it, because the
convention didn't exist until this change. Later changes write them first.

## Risks

- **Context that was always loaded is now loaded on demand.** If a skill doesn't trigger, a session
  works without the fixture rules. This is the riskiest part; the root file's Conventions name the
  skills and when to load them. The option not taken: keep everything in one long `CLAUDE.md`,
  which the article advises against.
- **The format hook rewrites a file after an edit,** so a session's next edit of that file may need
  a fresh read. Not taken: formatting only in `make verify`, which lets a session report done with
  a formatting failure.
- **The protected-path hook refuses a legitimate write.** It can't: the generators write through
  the shell, which the hook doesn't see, and `packages/` only asks.
- **No product risk.** No crate, host, spec or fixture changes.

## Proof

- Hook tests with sample input, as in spec.md.
- `make -n verify` lists the five commands in order; `make verify` ends with `verify: ok`.
- `jq . .claude/settings.json` parses.
- The four skills appear in the session's skill list after they are written.
- For the maintainer: start a new session at the repository root and confirm `/hooks` lists both
  hooks and `/agents` lists `verifier`.
