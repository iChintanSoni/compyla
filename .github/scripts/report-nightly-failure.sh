#!/usr/bin/env bash
# Reports a failed nightly run (#98): every failing workflow adds to one open issue, so a broken
# night is a single thread, not one issue per workflow per night. Called from a workflow's result
# job with GH_TOKEN (issues: write), GITHUB_REPOSITORY, GITHUB_WORKFLOW, GITHUB_SERVER_URL and
# GITHUB_RUN_ID set, as they are in Actions.
set -euo pipefail

title="Nightly run failed"
run_url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
line="- $(date -u +%Y-%m-%d): **$GITHUB_WORKFLOW** failed on \`main\` ($run_url)"

# Exact title match: the search is fuzzy, so filter its results.
number=$(gh issue list --repo "$GITHUB_REPOSITORY" --state open --search "in:title \"$title\"" \
  --json number,title --jq ".[] | select(.title == \"$title\") | .number" | head -n 1)

if [ -n "$number" ]; then
  gh issue comment "$number" --repo "$GITHUB_REPOSITORY" --body "$line"
else
  gh issue create --repo "$GITHUB_REPOSITORY" --title "$title" \
    --label "type: bug" --label "area: ci" --label "status: needs-triage" \
    --body "$(printf '%s\n\n%s\n%s\n' \
      "The scheduled run of every check on \`main\` failed. With nothing else changed, the cause is outside the repository: a new stable Rust, a runner image or a moved tool. Fix it, then close this issue; later failures add a comment while it is open." \
      "### Failures" "$line")"
fi
