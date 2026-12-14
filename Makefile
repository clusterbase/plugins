.PHONY: check fmt schema package-marketplace publish-marketplace sync-delegate-task

.DEFAULT_GOAL := check

canonical_skill := plugins/clusterbase-cli/skills/delegate-task
sandbox_skill := plugins/cluster-sandboxes/skills/delegate-task

sync-delegate-task:
	mkdir -p $(sandbox_skill)
	rsync -a --delete $(canonical_skill)/ $(sandbox_skill)/

check: package-marketplace
	python3 scripts/check_marketplace.py
	diff -r $(canonical_skill) $(sandbox_skill)
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	cargo build --locked --target-dir target --bin cluster-plugin
	python3 -B scripts/test_agents_catalog.py
	cargo package --locked --allow-dirty -p cluster-plugin-resources
	cargo run --locked --quiet --bin cluster-plugin -- schema --check schemas/plugin.schema.json
	@for package in plugins/*; do cargo run --locked --quiet --bin cluster-plugin -- validate "$$package" || exit 1; done

fmt:
	cargo fmt --all

schema:
	cargo run --locked --quiet --bin cluster-plugin -- schema --write schemas/plugin.schema.json

package-marketplace:
	scripts/build-marketplace
	mkdir -p target
	tar -czf target/clusterbase-marketplace.tar.gz -C dist/marketplace .

publish-marketplace:
	scripts/publish-marketplace

.PHONY: publish-agents
publish-agents:
	cargo build --locked --target-dir target --bin cluster-plugin
	python3 scripts/agents_catalog.py
