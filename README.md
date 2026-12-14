# Cluster Plugins

This repository owns the Cluster plugin packages, their Rust validator, and the Codex and Claude Code marketplace. Cluster Build installs revisions admitted by the Agents catalog. Agents and Build own execution and account connections.

## Package layout

Each directory under `plugins/` is an installable package. Its `.cluster-plugin/plugin.json` declares the package identity and contents. Edit skills under `skills/<skill>/` and slash commands under `commands/`. The shared `/publish` command lives in [Clusterbase CLI](plugins/clusterbase-cli/commands/publish.md).

MCP Builder and Skill Creator are separate plugins. Documents contains the Word, PDF, PowerPoint, and Excel skills. See the [package directories](plugins/) for the full inventory and [marketplace list](marketplace.json) for the subset shipped to Codex and Claude Code.

Set the package `icon` relative to the package root. A selectable skill declares
`mention.icon` relative to its own directory and `mention.brand_color` as
`#RRGGBB`. Both icons must be static square PNGs up to 256 pixels and 16 KiB.
Documents uses the Bulk Rounded Doc02, Pdf02, Ppt02 and Xls02 artwork.

## Develop and verify

```sh
make check
cargo run --bin cluster-plugin -- validate plugins/clusterbase-cli
```

`make check` builds and verifies the marketplace archive, checks the synchronized delegation skill, runs Rust formatting, Clippy and tests, packages the bundled instructions, and validates the schema and each shipped package. Rust integration tests and their fixtures live under `crates/cluster-plugins/tests/`. Marketplace checks live under `scripts/`.

Run `make fmt` to format Rust changes and `make schema` to regenerate `schemas/plugin.schema.json` after editing the contract in `crates/cluster-plugins/`. To import an exact Git revision into a local package store, use the matching command.

```sh
cargo run --bin cluster-plugin -- import-native SOURCE FULL_COMMIT PACKAGE_ROOT STORE
cargo run --bin cluster-plugin -- import-claude SOURCE FULL_COMMIT PLUGIN PUBLISHER STORE
```

## Install the Clusterbase plugins

Choose a plugin from `marketplace.json`, for example `mcp-builder`, `skill-creator`, or `clusterbase-cli`. The GitHub repository requires read access.

**Codex**

```sh
codex plugin marketplace add clusterbase/plugins@marketplace
codex plugin add mcp-builder@clusterbase
```

**Claude Code**

```sh
claude plugin marketplace add 'clusterbase/plugins#marketplace'
claude plugin install mcp-builder@clusterbase
```

To test your edits locally, run `make package-marketplace` and pass `"$PWD/dist/marketplace"` to your client's marketplace add command. The build generates both clients' manifests, copies tracked package resources, and writes `target/clusterbase-marketplace.tar.gz`. After merging, run `make publish-marketplace` from a clean checkout of the current `origin/main` to update the `marketplace` branch.

**Cluster Build** installs a revision admitted by the target Agents deployment. Use the selected plugin's revision and generation from the catalog.

```sh
cluster plugins --organization "$ORG" catalog
cluster plugins --organization "$ORG" install "cluster/$PLUGIN" "$REVISION" --generation "$GENERATION"
cluster plugins --organization "$ORG" inspect "cluster/$PLUGIN"
```

## Maintain the delegation skill

Edit `plugins/clusterbase-cli/skills/delegate-task/` and run `make sync-delegate-task`. Commit the resulting files in both packages. Each client can install either package independently. `make check` detects drift and validates each package manifest.

## Release the Agents catalog

Edit `catalog/agents.json` to select first-party packages and organization
defaults independently of the Codex and Claude marketplace. Each package name
must match its directory and the suffix of its Cluster ID. Changes to package
content use the last Git commit affecting that directory. Removing an entry
withdraws it from discovery and installation while retaining its revisions.

Run `make check` and then `make publish-agents` from a clean, full checkout
of the reviewed source commit. The publisher extends the previous
`agents-catalog` artifact branch and atomically pushes it and a digest tag.
A competing publication fails the fast-forward check. Rebuild against the new
tip. The printed SHA-256 pins the index, including defaults, listing status
and provenance-bound revisions. Set the Agents deployment pin to that digest.
The release contains no account connections or installation state.
