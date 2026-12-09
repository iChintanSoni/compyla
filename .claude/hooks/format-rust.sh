#!/bin/bash
# PostToolUse hook for Edit and Write: formats the Rust file that was just written, so a session
# never leaves `cargo fmt --all --check` failing. rustfmt formats that file and the out-of-line
# modules it declares, nothing else; the full checks stay in `make verify`. spikes/ is left alone:
# it is a separate workspace that CI doesn't format-check.
#
# The write has already happened, so it can't block. When it can't format, because jq or rustfmt is
# missing or the file doesn't parse yet, it exits 2, which shows the reason to Claude, and leaves the
# file as it is (#115).
set -u

report() {
  echo "format-rust.sh: $1" >&2
  exit 2
}

input=$(cat)
# Only a Rust file's path ends in .rs": anything else is left alone before jq is needed, so a
# missing jq is reported on Rust edits only.
[[ $input == *'.rs"'* ]] || exit 0
command -v jq >/dev/null 2>&1 || report "jq is not installed, so Rust files aren't formatted on write. Install jq (brew install jq, apt install jq), or run cargo fmt --all."
file=$(jq -r '.tool_input.file_path // empty' <<<"$input" 2>/dev/null) ||
  report "the tool call couldn't be read as JSON, so the file wasn't formatted. Run cargo fmt --all."

case "$file" in
  */crates/*.rs | */hosts/*.rs) ;;
  *) exit 0 ;;
esac
[ -f "$file" ] || exit 0

command -v rustfmt >/dev/null 2>&1 || report "rustfmt is not on PATH, so $file wasn't formatted. Install it with rustup component add rustfmt."
if ! errors=$(rustfmt --edition 2024 "$file" 2>&1 >/dev/null); then
  report "rustfmt couldn't format $file, which is left as it is:
$(head -n 20 <<<"$errors")"
fi
exit 0
