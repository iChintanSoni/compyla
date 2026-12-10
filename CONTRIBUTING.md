# Contributing to Compyla

Compyla turns markdown into Office documents (docx, pptx, xlsx) and pdf, against a written spec.
Issues and discussions are open to everyone. Code contributions from outside aren't open yet; this
file describes how the work is done, for maintainers and for anyone reading along.

## Where things live

| What | Where |
|------|-------|
| The spec (normative) | [`docs/markdown-spec.md`](docs/markdown-spec.md), with its change log (C-numbers) |
| Architecture decisions | [`docs/architecture.md`](docs/architecture.md) (D-numbers) |
| Phases and status | [`docs/roadmap.md`](docs/roadmap.md), the [milestones](https://github.com/iChintanSoni/compyla/milestones) and the [project board](https://github.com/users/iChintanSoni/projects/9) |
| Diagnostics registry, IR and report schemas | [`spec/`](spec) |
| Conformance suites | [`spec/conformance/`](spec/conformance) ([README](spec/conformance/README.md)) |
| Guides and the contributor handbook | the [wiki](https://github.com/iChintanSoni/compyla/wiki) |

The spec and the decisions stay in the repository, so they are reviewed in pull requests, checked by
CI and versioned with the code. The wiki holds guides that point back to them.

## Issues

Every piece of work is an issue: a bug, a feature, a spec change, a real-viewer finding, a
conformance gap, a task or a docs fix. [Pick the form that fits](https://github.com/iChintanSoni/compyla/issues/new/choose);
questions and early ideas go to [Discussions](https://github.com/iChintanSoni/compyla/discussions).

Triage gives each issue a `type:`, an `area:`, a `priority:`, and a milestone (the phase), and puts
it on the project board. A review finding that isn't fixed in its pull request becomes an issue, so
nothing is left only in a comment.

## The flow for every change

The flow follows Anthropic's
[AI-native SDLC playbook](https://claude.com/resources/articles/the-ai-native-sdlc-playbook), with
its artifact names: [`intent/README.md`](intent/README.md).

1. **Start from an issue.** Branch from `main` as `<issue>-<slug>`
   ([Branches and merges](#branches-and-merges)).
2. **Plan, design, then plan the build.** In `intent/<issue>-<slug>/`, commit `intent.md` (the
   problem and the outcome), then `spec.md` (the design, and what it changes in the contracts), then
   `plan.md` (files, order, risks, proof). A chore, a dependency bump and review fixes need only the
   issue.
3. **Spec first.** A behavior change starts in `docs/markdown-spec.md`: the text, a C-numbered entry
   in the change log, and the diagnostics registry if codes change.
4. **Implement it with tests:** unit and integration tests, and conformance fixtures that pin the
   behavior (generated binaries come from scripts in `spec/tools/`, never hand-made). When the
   implementation departs from `plan.md`, update it in the same commit.
5. **Run everything locally:**
   ```bash
   make verify    # fmt and clippy, the fuzz crate's too, cargo deny, cargo test, check.mjs --schemas and check_templates.py, the oracle
   ```
   The render suite needs `uv`; the oracle needs the prototype built (`pnpm install && pnpm build`);
   `cargo deny` needs `cargo install cargo-deny --version 0.22.2 --locked`.
6. **Check output in real viewers** when it changes: open it in PowerPoint, Excel or Word, with no
   repair prompt and a clean accessibility check.
7. **Open a pull request** that closes the issue, and fill in its checklist.
8. **Independent review** against [`REVIEW.md`](REVIEW.md). Fix every finding, or file it as an
   issue. Fix commits are reviewed too.
9. **CI green** on the final commit. `main` is protected: changes arrive only through pull requests
   with passing checks, and history stays linear (rebase merges).
10. **Merge**, then move the issue to Done and pick the next.

Nothing moves to the next milestone while a finding, a doubt or an offer from the current one is
still open.

## Branches and merges

- **One issue, one branch that merges,** named `<issue>-<slug>`: the issue number, then a few
  lowercase words joined by hyphens, such as `128-branching-strategy`, with no type prefix such as
  `ci/` or `chore/` (the issue's `type:` label carries that). The change's intent folder takes the
  same name, `intent/128-branching-strategy/`. Branches older than this rule (`text-model`,
  `ci/112-template-drift`, `chore/136-node-26`) keep their names in history.
- **Short-lived:** a branch lives until its pull request merges, and GitHub deletes it then (the
  repository's "Automatically delete head branches" setting). When a pull request closes without
  merging, delete its branch by hand.
- **Dependabot** names its own branches under `dependabot/<ecosystem>/`, such as
  `dependabot/cargo/sha2-0.11.1`, or `dependabot/cargo/rust-ba21f8f0ce` for a grouped update, and
  deletes them itself when their pull request closes.
- **Throwaway branches,** such as one that fails on purpose to prove a CI check, take the number of
  the issue they serve and a slug of their own (`98-failing-check`), open as a draft pull request,
  never merge, and are deleted once they've shown what they were for.
- **Keep up with `main` by rebasing,** never by merging `main` in: the ruleset requires the branch
  to be up to date and history to be linear. Then force-push only your own branch:
  ```bash
  git fetch origin main && git rebase origin/main && git push --force-with-lease --force-if-includes
  ```
  `--force-if-includes` refuses the push when the remote branch holds commits you haven't
  integrated, even after a fetch. If the push is refused, `git fetch origin <branch>`, rebase onto
  it, then onto `origin/main` again. Push a new branch the first time with
  `git push -u origin <branch>`.
- **Review fixes are new commits** with the subject "Fix the review of …", not amended into or
  squashed with earlier ones, so a reviewer sees what changed and `main` keeps the record.
- **Partly enforced:** the "Branch names" ruleset rejects creating a branch whose name doesn't
  start with a digit, other than `main` and `dependabot/**`, with no bypass. The full
  `<issue>-<slug>` pattern would need GitHub's "Restrict branch names" rule, which only
  organizations on an Enterprise plan have, so the rest of the name is checked by the review.
  Branches that GitHub or a tool names for you are rejected too: the Revert button's
  `revert-<n>-…`, the web editor's `<user>-patch-1`, and a Claude Code cloud session's
  `claude/…`. Create those branches locally under an `<issue>-<slug>` name, or tell the session
  which branch to push to.

**Merging.** Pull requests merge by rebase only. Each commit of the branch lands on `main` as its
own commit, in order, so each one has to read well on its own (the commit rule under
[Engineering rules](#engineering-rules)).

**Signatures.** Commits are signed locally (`git config commit.gpgsign true`, with the key added to
GitHub), the commits an agent makes in your checkout included, so a pull request's commits show as
Verified. A rebase merge rewrites each commit, and GitHub can't sign the rewrite with your key, so
the commits on `main` show as unverified. That is accepted (#130): the signed originals stay
reachable from the pull request (`refs/pull/<n>/head`), and the ruleset doesn't require signatures,
since requiring them would reject the rebase merges. Signing is never turned off to get a commit
through (`--no-gpg-sign`, `-c commit.gpgsign=false`): when it fails, fix the key or the agent, or
ask. A session without the key, such as a cloud session, makes unsigned commits, and its pull
request says so. The alternatives were ruled out:

| Option | Why not |
|--------|---------|
| Squash merge | Signed by GitHub, but one commit per pull request loses the history and the review-fix commits |
| Merge commits | Signed by GitHub, but history stops being linear |
| Fast-forward | GitHub has no fast-forward merge method; pushing one by hand keeps the signed commits, but needs a ruleset bypass that lets any push reach `main`, an agent's mistake included |

**Releases** are tags on `main` (`vX.Y.Z`). Whether a patch to an older release needs a release
branch is decided with #29, before the first publish.

The rulesets are enforced in the repository's settings: "Protect main" and "Branch names". A copy
of each is kept in [`.github/rulesets/`](.github/rulesets) (`protect-main.json`,
`branch-names.json`), in the shape the rulesets REST API accepts, so a change to one shows up in
history. The copies are kept in step by hand: after changing a ruleset, export it again in the same
pull request that needs the change. Set `name` and `file` for the ruleset you changed, either
`name="Protect main" file=protect-main.json` or `name="Branch names" file=branch-names.json`, then:

```bash
id=$(gh api 'repos/{owner}/{repo}/rulesets' --jq ".[] | select(.name == \"$name\").id")
gh api "repos/{owner}/{repo}/rulesets/$id" \
  --jq '{name,target,enforcement,conditions,bypass_actors,rules}' | jq -S . > ".github/rulesets/$file"
```

## Engineering rules

- **Determinism:** the same input gives the same bytes on every platform (markdown-spec.md §13).
- **Hostile input:** every reader enforces its limits on the bytes themselves (§12).
- **One core:** the Rust core is shared by every host; hosts stay thin.
- **Commits:** an imperative subject of at most 72 characters, without a trailing period; a body
  saying what changed and why. Run `make setup` once per clone: it sets `.gitmessage` as the commit
  template and installs a `commit-msg` hook (`.githooks/`) that runs the check CI runs
  (`.github/scripts/check-commit-message.sh`). The "Commit messages" job fails a pull request whose
  commit has a longer subject, a trailing period, a `fixup!`, `squash!` or `WIP` subject, no blank
  line after the subject or no body (Dependabot's commits are exempt). A body of only trailers
  (`Co-Authored-By:`, `Claude-Session:`, `Closes #…`) doesn't count. The hook also stops a `git
  merge` message and a `git commit --fixup`: branches are rebased, and a fixup is squashed before
  the push.

## Security

Never report a vulnerability in a public issue: see [SECURITY.md](SECURITY.md).

## Conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
