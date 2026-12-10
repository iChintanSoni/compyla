#!/usr/bin/env bash
# Checks commit messages against the commit rule (#129): an imperative subject of at most 72
# characters, no trailing period, no fixup!/squash!/WIP subject, a blank line after the subject, and
# a body that says what changed and why. One script for the `commit-msg` hook and for CI.
#
#   check-commit-message.sh --file <path>       one message, as git hands it to `commit-msg`
#   check-commit-message.sh --range <base>..<head>   every commit in the range (CI)
#
# Dependabot's commits (and merge commits, which a branch shouldn't hold) are exempt from "a body":
# Dependabot's messages are generated.
set -euo pipefail

MAX=72
status=0

# check <label> <message>: prints one error per broken rule, naming the commit and the rule.
check() {
  local label=$1 message=$2 subject second body
  subject=$(printf '%s\n' "$message" | sed -n '1p')
  second=$(printf '%s\n' "$message" | sed -n '2p')
  # The body is what follows the subject, without trailers (`Key: value` lines), so a message
  # holding only `Co-Authored-By:` lines still counts as having none.
  body=$(printf '%s\n' "$message" | sed '1d' | grep -v -E '^[[:space:]]*$' \
    | grep -v -E '^[A-Za-z][A-Za-z-]*: ' || true)

  fail() {
    echo "::error title=Commit message::$label: $1" >&2
    status=1
  }

  if [ -z "$subject" ]; then
    fail "the subject is empty (rule: a subject line, imperative, at most $MAX characters)"
    return
  fi
  if [ "${#subject}" -gt "$MAX" ]; then
    fail "the subject is ${#subject} characters (rule: at most $MAX): $subject"
  fi
  case $subject in
    *.) fail "the subject ends with a period (rule: no trailing period): $subject" ;;
  esac
  case $subject in
    fixup!* | squash!* | amend!*) fail "the subject starts with an autosquash prefix, so the commit wasn't squashed (rule: no fixup!/squash!): $subject" ;;
  esac
  case $subject in
    WIP | WIP[:\ ]* | wip | wip[:\ ]* | \[WIP\]*) fail "the subject marks unfinished work (rule: no WIP commits): $subject" ;;
  esac
  if [ -n "$second" ]; then
    fail "line 2 isn't blank (rule: a blank line between the subject and the body)"
  fi
  if [ -z "$body" ] && [ "${SKIP_BODY:-false}" != "true" ]; then
    fail "there is no body (rule: the body says what changed and why): $subject"
  fi
}

case ${1:-} in
  --file)
    # git's own comment lines are not part of the message.
    message=$(grep -v '^#' "${2:?path}" || true)
    check "this message" "$message"
    ;;
  --range)
    range=${2:?base..head}
    for sha in $(git rev-list --reverse "$range"); do
      label="$(git log -1 --format='%h %s' "$sha")"
      # Merge commits aren't allowed on a branch (rebase flow); the ruleset rejects them at merge.
      parents=$(git log -1 --format='%p' "$sha" | wc -w | tr -d ' ')
      skip=false
      if [ "$parents" -gt 1 ]; then skip=true; fi
      case "$(git log -1 --format='%ae' "$sha")" in
        *dependabot*) skip=true ;;
      esac
      SKIP_BODY=$skip check "$label" "$(git log -1 --format='%B' "$sha")"
    done
    ;;
  *)
    echo "usage: $0 --file <path> | --range <base>..<head>" >&2
    exit 2
    ;;
esac

exit "$status"
