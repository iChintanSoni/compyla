---
name: write-intent
description: Write a change's intent.md, the Plan-stage artifact, from the repository template. Use when the user describes a problem, idea, bug or feature to capture before design, asks for an intent or proto-spec, or starts work on a feature, spec change or bug fix whose issue has no intent/<issue>-<slug>/intent.md yet. Not needed for a chore, a dependency bump or review fixes.
---

# Write intent.md

`intent.md` records a problem and the outcome wanted, before any design. Layout and stages:
`intent/README.md`.

1. **Find the issue.** Every change starts from a GitHub issue. If there is none, create it with the
   form that fits (`.github/ISSUE_TEMPLATE/`), with `type:`, `area:` and `priority:` labels and the
   phase's milestone.
2. **Make the problem concrete.** Ask until you can say who is affected, what happens today, and how
   the outcome would be checked. Read the spec sections, decisions and code the problem touches, so
   the constraints are real ones.
3. **Write `intent/<issue>-<slug>/intent.md`** from `intent/templates/intent.md`, keeping its five
   headings: Problem, Proposed outcome, Affected users and systems, Constraints, Open questions.
   `<slug>` is the branch's slug.
4. **Keep design out of it.** A solution belongs in `spec.md`. If the user already chose one, record
   it under Constraints as their decision.
5. **List what is undecided** under Open questions, each with who decides it. Don't guess an answer
   to close one.
6. **Show it to the user for correction**, then commit it on the change's branch. Link the folder
   from the issue.

An accepted `intent.md` is the go-ahead for the `write-spec` skill.
