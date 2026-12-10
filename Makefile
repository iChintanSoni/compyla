# One command per check, each exiting non-zero on failure. `make verify` is what a change must pass
# before its pull request. CI calls these targets rather than repeating their commands, so the two
# can't drift apart (#114); deny runs through its action, and the MSRV and wasm jobs are CI's own.

.PHONY: setup build lint fuzz deny test spec oracle verify

# One-time, per clone: the commit message template and the `commit-msg` hook that runs the same
# check as CI's "Commit messages" job (#129). Local to this clone's git config.
setup:
	git config commit.template .gitmessage
	git config core.hooksPath .githooks

build:
	cargo build --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

# The fuzz crate (crates/compyla-fonts/fuzz) is outside the workspace, with its own lockfile: it is
# formatted and linted here so it can't rot unseen (#114). `--locked` fails on a stale lockfile, as
# after a change to compyla-fonts' dependencies: refresh it with
# `cargo update --manifest-path crates/compyla-fonts/fuzz/Cargo.toml --workspace`. cargo-deny doesn't
# check it, deliberately: its own dependencies (libfuzzer-sys) build a test tool and never ship.
# Fuzzing itself needs nightly and cargo-fuzz (#26).
fuzz:
	cargo fmt --manifest-path crates/compyla-fonts/fuzz/Cargo.toml --check
	cargo clippy --locked --manifest-path crates/compyla-fonts/fuzz/Cargo.toml -- -D warnings

# Licences, sources, bans and advisories of the Rust dependencies, by deny.toml (#100). Needs
# `cargo install cargo-deny --version 0.22.2 --locked`, the version CI's pinned action runs.
deny:
	cargo deny check

test:
	cargo test --workspace

# Spec artifact consistency and JSON Schema validation (uses uvx), then the template packages
# against their generating scripts (#112).
spec:
	node spec/tools/check.mjs --schemas
	python3 -I spec/tools/check_templates.py

# Fixtures against the TypeScript prototype (needs `pnpm install && pnpm build`, and uv).
oracle:
	node spec/tools/oracle.mjs

verify: lint fuzz deny test spec oracle
	@echo "verify: ok"
