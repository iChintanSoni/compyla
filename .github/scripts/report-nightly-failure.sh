#!/usr/bin/env bash
# Reports a failed nightly or manual run (#98) as an issue. Every failing workflow adds to one open
# issue per title, so a broken night is one thread, not one issue per workflow per night. A manual
# run gets a title of its own, so trying a branch by hand never lands in the nightly thread. Called
# from a workflow's result job with GH_TOKEN (issues: write); the GITHUB_* variables it reads are
# set in Actions.
set -euo pipefail

run_url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
line="- $(date -u +%Y-%m-%d): **$GITHUB_WORKFLOW** failed on \`$GITHUB_REF_NAME\` ($run_url)"
if [ "$GITHUB_EVENT_NAME" = "schedule" ]; then
  TITLE="Nightly run failed"
  about="The scheduled run of every check on \`main\` failed. If nothing in the repository changed \
since the last green run, the cause is outside it: a new stable Rust, a runner image or a moved tool."
else
  TITLE="Manual run failed: $GITHUB_REF_NAME"
  about="A run started by hand on \`$GITHUB_REF_NAME\` failed."
fi
export TITLE

# Listed rather than searched: the search index lags, so an issue the other workflow just opened
# could be missed and a second one opened. The title reaches jq through the environment, so a
# branch name can't change the filter.
# shellcheck disable=SC2016 # $ENV is jq's, not the shell's
number=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --label "area: ci" --limit 200 \
  --json number,title --jq 'map(select(.title == $ENV.TITLE))[0].number // empty')

if [ -n "$number" ]; then
  gh issue comment "$number" --repo "$GITHUB_REPOSITORY" --body "$line"
else
  gh issue create --repo "$GITHUB_REPOSITORY" --title "$TITLE" \
    --label "type: bug" --label "area: ci" --label "status: needs-triage" \
    --body "$(printf '%s Fix it, then close this issue; later failures add a comment while it is open.\n\n### Failures\n%s\n' "$about" "$line")"
fi
