#!/usr/bin/env bash
# Decides whether a workflow run failed (#146). `needs.<job>.result` is one aggregate per job, and
# for a matrix job a single cancelled leg can leave it green (seen on #145), so a result job built
# on it alone passes with a platform untested. This lists the run's own jobs, every matrix leg included, and
# fails on any that finished with anything but success or skipped. The result job itself is still
# running, so its conclusion is null and it never counts. Writes `failed=true|false` to
# GITHUB_OUTPUT. Called from a workflow's result job with GH_TOKEN (actions: read) and
# NEEDS_FAILED, the verdict from `needs`; the GITHUB_* variables are set in Actions.
set -euo pipefail

: "${NEEDS_FAILED:?}"

# The attempt is named, so a re-run judges its own jobs and not the first attempt's.
bad=$(gh api --paginate \
  "repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" \
  --jq '.jobs[] | select(.conclusion != null and (.conclusion | IN("success", "skipped") | not)) | "\(.name): \(.conclusion)"')

if [ -n "$bad" ]; then
  echo "::error::Jobs that did not pass:"
  echo "$bad"
fi
if [ -n "$bad" ] || [ "$NEEDS_FAILED" = "true" ]; then
  echo "failed=true" >> "$GITHUB_OUTPUT"
else
  echo "failed=false" >> "$GITHUB_OUTPUT"
fi
