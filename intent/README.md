# Intent

Every change carries three artifacts, committed here in order. The names and the order come from
Anthropic's [AI-native SDLC playbook](https://claude.com/resources/articles/the-ai-native-sdlc-playbook);
each one, once accepted, starts the next stage.

```
intent/<issue>-<slug>/
  intent.md   Plan    the problem and the outcome wanted, before any design
  spec.md     Design  what will be built, and what it changes in the contracts
  plan.md     Build   files, order, risks and proof, written in plan mode
```

`<issue>` is the GitHub issue number and `<slug>` is the branch's slug, so
`intent/92-ai-native-sdlc/` belongs to issue #92 and branch `92-ai-native-sdlc`.

## Which record holds what

| Record | Holds |
|--------|-------|
| The GitHub issue | Status, labels, milestone and the board item. It links to this folder |
| `intent.md`, `spec.md`, `plan.md` | The content of the change. Each names its issue |
| `docs/markdown-spec.md`, `docs/architecture.md`, `spec/` | The product's contracts (D16). A change's `spec.md` says which sections, C-rows, codes and fixtures it adds or changes; it never restates them |

A change's `spec.md` is the design of one change. `docs/markdown-spec.md` stays the normative spec
of the product, and a behavior change still lands there first.

## The stages

1. **Plan.** Describe the problem to Claude, work it until it's concrete, then have the
   `write-intent` skill write `intent.md` from [`templates/intent.md`](templates/intent.md).
   Correct it and commit it. Accepting it is the go-ahead for design.
2. **Design.** The `write-spec` skill turns the accepted `intent.md` into `spec.md` from
   [`templates/spec.md`](templates/spec.md), under the spec, the decisions and `CLAUDE.md`. It must
   flag every area of concern, above all where two rules can't both hold. Resolve the concerns,
   then commit `spec.md` next to `intent.md`.
3. **Build.** Start Claude Code in plan mode with both files. Question the plan until an engineer
   who never saw the conversation could implement the change from it alone, then commit it as
   `plan.md` ([`templates/plan.md`](templates/plan.md)) and implement. When the implementation
   departs from the plan, update `plan.md` in the same commit.

The three files arrive in the change's own pull request, as its first commits, so the review can
check the diff against them (`REVIEW.md`, the Compliance pass).

## What needs the chain

A feature, a spec change and a bug fix carry all three files. A chore, a dependency bump and the
commits that fix a review of an open pull request need only the issue.

## After the merge

The folder stays. Git history is the audit trail: who wrote the intent, what the spec said when the
plan was accepted, and how the plan moved while it was built.
