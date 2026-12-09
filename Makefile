# One command per check, each exiting non-zero on failure. `make verify` is what a change must pass
# before its pull request; CI runs the same checks.

.PHONY: build lint deny test spec oracle verify

build:
	cargo build --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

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

verify: lint deny test spec oracle
	@echo "verify: ok"
