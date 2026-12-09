# One command per check, each exiting non-zero on failure. `make verify` is what a change must pass
# before its pull request; CI runs the same checks.

.PHONY: build lint test spec oracle verify

build:
	cargo build --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

test:
	cargo test --workspace

# Spec artifact consistency and JSON Schema validation (uses uvx).
spec:
	node spec/tools/check.mjs --schemas

# Fixtures against the TypeScript prototype (needs `pnpm install && pnpm build`, and uv).
oracle:
	node spec/tools/oracle.mjs

verify: lint test spec oracle
	@echo "verify: ok"
