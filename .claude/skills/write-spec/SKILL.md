---
name: write-spec
description: Turn an accepted intent.md into the change's spec.md, the Design-stage artifact. Use when the user accepts an intent, asks to design or specify a change, or when intent/<issue>-<slug>/ has an intent.md and no spec.md.
---

# Write spec.md

`spec.md` is the design of one change. It is not the product spec: `docs/markdown-spec.md`,
`docs/architecture.md` and `spec/` stay the contracts (D16), and `spec.md` says what it changes in
them. Layout and stages: `intent/README.md`.

1. **Read the accepted `intent.md`**, then every contract it touches: the `§` sections of
   `docs/markdown-spec.md`, the `Dn` decisions in `docs/architecture.md`, the registry and the
   fixtures nearby.
2. **Write `intent/<issue>-<slug>/spec.md`** from `intent/templates/spec.md`:
   - **Requirements** are numbered and each one can be checked.
   - **Design** says where the behavior lives and why. Placement, inference and fit decisions
     belong in compose (`validate/`), not in a renderer (D15); hosts only do argv, I/O and
     presentation (D8); core does no I/O (D11).
   - **Contract changes** lists the sections, the new C-row, codes with their severity and strict
     promotion, and schemas. "None" when the change alters no behavior.
   - **Fixtures and tests** names what pins each requirement. A behavior change without a fixture
     isn't done.
3. **Hold it to the standing rules:** determinism (§13), hostile input (§12), nothing dropped
   silently (§11.1), no `unsafe`, MSRV 1.89.
4. **Describe clearly any areas of concern**, especially where two rules contradict each other and
   you can't satisfy both. Name who resolves each one. Don't resolve a contradiction by picking a
   side silently.
5. **Show it to the user.** Resolve the concerns with them before anything else, then commit
   `spec.md` next to `intent.md`.

An accepted `spec.md` starts plan mode: the plan is committed as `plan.md` from
`intent/templates/plan.md`. If the change alters behavior, the `spec-change` skill gives the order
of work.
