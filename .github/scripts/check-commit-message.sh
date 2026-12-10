#!/usr/bin/env bash
# Checks commit messages against the commit rule (#129): an imperative subject of at most 72
# characters, no trailing period, no fixup!/squash!/WIP subject, a blank line after the subject, and
# a body that says what changed and why. One script for the `commit-msg` hook and for CI.
#
#   check-commit-message.sh --file <path>       one message, as git hands it to `commit-msg`
#   check-commit-message.sh --range <base>..<head>   every commit in the range (CI)
#
# Dependabot's commits are exempt from every rule, since its messages are generated, and merge
# commits (which a branch shouldn't hold) from the body rule. Run by hand, `--file` also rejects a
# `git merge` message and a `git commit --fixup`: a branch is rebased, and a fixup must be squashed
# before it is pushed.
set -euo pipefail

# Count characters, not bytes, whatever the caller's locale.
export LC_ALL=C.UTF-8 2>/dev/null || export LC_ALL=en_US.UTF-8

MAX=72
status=0

# check <label> <message>: prints one error per broken rule, naming the commit and the rule.
check() {
  local label=$1 message=$2 subject second body
  message=$(printf '%s\n' "$message" | tr -d '\r')
  subject=$(printf '%s\n' "$message" | sed -n '1p')
  second=$(printf '%s\n' "$message" | sed -n '2p')
  # The body is what follows the subject, without the trailers in use (see .gitmessage), so a
  # message holding only those still counts as having none. Other `Word: ...` lines are prose.
  body=$(printf '%s\n' "$message" | sed '1d' | grep -v -E '^[[:space:]]*$' \
    | grep -v -E -i '^(Co-Authored-By|Claude-Session|Signed-off-by|Reviewed-by): |^(Closes|Fixes|Refs) #[0-9]+[[:space:]]*$' || true)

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
    [Ww][Ii][Pp] | [Ww][Ii][Pp][:\ -]* | \[[Ww][Ii][Pp]\]*) fail "the subject marks unfinished work (rule: no WIP commits): $subject" ;;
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
    # Everything from the `-v` scissors line on is the diff, and `#` lines are comments.
    message=$(sed '/^# -* >8 -*$/,$d' "${2:?path}" | grep -v '^#' || true)
    check "this message" "$message"
    ;;
  --range)
    range=${2:?base..head}
    for sha in $(git rev-list --reverse "$range"); do
      label="$(git log -1 --format='%h %s' "$sha")"
      # Merge commits aren't allowed on a branch (rebase flow); the ruleset rejects them at merge.
      parents=$(git log -1 --format='%p' "$sha" | wc -w | tr -d ' ')
      case "$(git log -1 --format='%ae' "$sha")" in
        *dependabot*) continue ;;
      esac
      skip=false
      if [ "$parents" -gt 1 ]; then skip=true; fi
      SKIP_BODY=$skip check "$label" "$(git log -1 --format='%B' "$sha")"
    done
    ;;
  *)
    echo "usage: $0 --file <path> | --range <base>..<head>" >&2
    exit 2
    ;;
esac

exit "$status"
