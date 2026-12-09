#!/bin/bash
# PreToolUse hook for Edit, Write and NotebookEdit: guards the paths CLAUDE.md protects.
#
#   template packages   refused: they come from their generating scripts
#   packages/           asks: the TypeScript prototype is frozen as the conformance oracle
#
# It reads the tool call as JSON on stdin and answers with a permission decision. It sees only the
# file tools: a shell command that writes to these paths is not checked here. For that,
# spec/tools/check_templates.py (`make spec` and CI) catches a package that differs from its
# generator (#112).
#
# When it can't decide, it blocks (exit 2, which refuses the tool call and shows the reason to
# Claude), rather than letting a write to a protected path through (#115).
set -u

refuse() {
  echo "protect-paths.sh: $1, so this write is refused." >&2
  exit 2
}

input=$(cat)
command -v jq >/dev/null 2>&1 || refuse "jq is not installed (brew install jq, apt install jq), and protected paths can't be checked without it"
file=$(jq -r '.tool_input.file_path // .tool_input.notebook_path // empty' <<<"$input" 2>/dev/null) ||
  refuse "the tool call couldn't be read as JSON"
[ -n "$file" ] || refuse "the tool call names no file"

# Make the path relative to the repository, also inside an agent worktree.
# Both sides are resolved first, so `..`, `//`, a trailing slash or a symlinked root can't hide a path.
resolve_dir() { (cd "$1" 2>/dev/null && pwd -P) || printf '%s' "${1%/}"; }
# Claude Code sets CLAUDE_PROJECT_DIR; without it, the file's own repository is the root.
root=$(resolve_dir "${CLAUDE_PROJECT_DIR:-$(git -C "$(resolve_dir "$(dirname "$file")")" rev-parse --show-toplevel 2>/dev/null || pwd)}")
file="$(resolve_dir "$(dirname "$file")")/$(basename "$file")"
rel="${file#"$root"/}"
case "$rel" in
  .claude/worktrees/*/*) rel="${rel#.claude/worktrees/*/}" ;;
esac

decide() {
  jq -n --arg decision "$1" --arg reason "$2" '{
    hookSpecificOutput: {
      hookEventName: "PreToolUse",
      permissionDecision: $decision,
      permissionDecisionReason: $reason
    }
  }'
  exit 0
}

shopt -s nocasematch
case "$rel" in
  *.potx | *.pptx | *.potm | *.pptm | *.dotx | *.docx | *.dotm | *.docm | *.xltx | *.xlsx | *.xltm | *.xlsm)
    decide deny "Template and document packages are never written by hand. Edit the generator and regenerate: python3 -I spec/tools/make_templates.py (fixture templates) or python3 -I crates/compyla-pptx/house/make_house.py (house.potx). See the conformance-fixtures skill."
    ;;
  packages/*)
    decide ask "packages/ is the TypeScript prototype, frozen as the conformance oracle until Phase D. New work goes in crates/ and hosts/. Approve only for a change the issue calls for, such as a dependency fix."
    ;;
esac
exit 0
