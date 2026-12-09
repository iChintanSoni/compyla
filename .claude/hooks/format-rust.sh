#!/bin/bash
# PostToolUse hook for Edit and Write: formats the Rust file that was just written, so a session
# never leaves `cargo fmt --all --check` failing. rustfmt formats that file and the out-of-line
# modules it declares, nothing else; the full checks stay in `make verify`. spikes/ is left alone:
# it is a separate workspace that CI doesn't format-check. It never blocks: a file that doesn't
# parse yet is left as it is.
set -u

input=$(cat)
file=$(jq -r '.tool_input.file_path // empty' <<<"$input" 2>/dev/null)

case "$file" in
  */crates/*.rs | */hosts/*.rs) ;;
  *) exit 0 ;;
esac
[ -f "$file" ] || exit 0

rustfmt --edition 2024 "$file" >/dev/null 2>&1
exit 0
