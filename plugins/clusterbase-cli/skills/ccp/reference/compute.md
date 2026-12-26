## Compute services

Compute services are long-running workloads reached at
`<name>.clusterbase.dev`. They are separate from serverless Apps and use
`cluster.toml`.

### Deploy

Use `--root-disk-gib` on initial deploy to select a published disk size.

```sh
# Build a native binary from go.mod or Cargo.toml in the project root
ccp compute deploy --name N --port P [--org-id O] [-y]

# Build a root Dockerfile and push the image with local Docker credentials
ccp compute deploy --name N --image-repo REGISTRY/TEAM/APP --port P [-y]

# Deploy an existing container image
ccp compute deploy --name N --image I --port P [--org-id O] [-y]

# Native binary; auto selects Alpine for musl/static and Debian for glibc
ccp compute deploy --name N --binary ./server --runtime auto --port P [--org-id O] [-y]

# Optional published VM shape (flags must be paired)
ccp compute deploy --name N --port P --vcpu 2 --memory-mb 1024
```

Go takes precedence over Rust when both manifests exist. Either native marker
takes precedence over a Dockerfile. Use `--image-repo` on each deploy that
should rebuild the Dockerfile, including in a mixed project. Docker Buildx
publishes a Linux amd64 image with a unique tag and CCP deploys its digest.
A subsequent image deploy without a source flag uses the committed image ref.
Compute needs pull access to the repository. A root `package.json` alone
requires an explicit deployment source.

Source-mode builds shell out to a host toolchain: Go projects need `go`; Rust
projects need `cargo` + the `x86_64-unknown-linux-musl` target (plus, on macOS,
the `x86_64-linux-musl-gcc` cross-linker from
`brew install FiloSottile/musl-cross/musl-cross`). Run `ccp doctor` to see which
of these are installed and how to install any that are missing (`--binary` with
a pre-built static Linux ELF, or `--image`, skips the local toolchain entirely).

Native binaries must be non-empty and no larger than 256 MiB. If a download
or verification fails, the previous executable stays in place.

Binary workload environment values and arguments preserve literal whitespace,
newlines, quotes and shell metacharacters. Pass PEM credentials as their actual
multiline value; do not convert newlines into literal `\\n` sequences. Environment
names must be shell identifiers, and values and arguments cannot contain NUL.

Deployment and restart may take several minutes while the guest starts and
health checks settle. Let the command finish. If interrupted, check the existing
service before deploying again; use its service ID to continue an existing
operation instead of creating a duplicate.

First deploy creates the service, writes the description to `cluster.toml`
(commit it) and this machine's link to `.ccp/compute-link.json` (gitignored).
Redeploy reads the link or `--service-id` and PATCH-updates the service. Mode is
immutable; edit the manifest and use `ccp compute deploy` to switch modes.

Binary paths are resolved against the project directory for reading and
uploading, but remain portable in `cluster.toml`: relative spellings such as
`./server` are preserved, an absolute path inside the project is recorded as
`./…`, and an absolute path outside the project remains absolute to make its
machine-local nature explicit. Redeploy does not rewrite `[binary].path`.

Binary runtimes are `auto`, `alpine`, and `debian`. Resolution precedence is
`--runtime` → `[binary].runtime` → `auto`. `auto` routes static/musl ELFs to
Alpine and glibc ELFs to Debian; explicit incompatible combinations fail before
upload. The successful deploy writes the concrete runtime to
`[binary].runtime`. Runtime is immutable for an existing service, so changing
between Alpine and Debian requires `ccp compute deploy`.

Compute resources may be omitted to use the runtime default, or selected with
paired `--vcpu` and `--memory-mb` flags / a `[resources]` manifest block. The
published shapes are `1/256`, `1/512`, `2/1024`, `4/2048`, and `4/4096`
(vCPU/MiB). The boot shape is immutable after creation; edit `[resources]` and run
`ccp compute deploy` to change shape. `compute list` and `compute status` show the persisted boot shape.

Use `ccp compute scale [SERVICE] --memory-mib MIB` to change usable guest memory within the boot ceiling. CCP prints the operation UUID before sending the request. Reuse it with `--operation-id UUID` and the same target after a pending or lost reply. A confirmed change starts a new billing interval. A refused change retains the current allocation and billing interval.

New one-vCPU services use Shared CPU, including the default shape. The guest
sees one vCPU and can sustain up to half a host CPU even on an idle node.
The tier price stays the same. Redeploy, restart, and resume retain the recorded
CPU policy.

### Replace immutable configuration

Ordinary deploy detects immutable changes automatically and asks before replacing.
Mutable changes continue to redeploy the existing service.

```sh
# After editing cluster.toml, review the plan and confirm interactively
ccp compute deploy

# Explicit consent for automation; non-interactive replacement requires -y or --yes
ccp compute deploy -y # --yes is equivalent
```

Replacement requires this project's existing local link and a valid compute
`cluster.toml`. It reads the manifest and `.env`; put overrides in those files
before replacing. Source/name/resource/env overrides must be moved into those files when
replacement is needed. An explicit `--service-id` must match the local link. An optional `--org-id` must match the linked service.
The plan names changed immutable fields and shows existing/requested resources.

CCP prepares and uploads binaries before deleting the old service. Replacement
then deletes the old guest and creates a new service: expect an interruption,
loss of the old guest filesystem and deployment history, and new service/VM IDs.
The existing service name and built-in public hostname are preserved, including
a per-environment name previously set with `--name`. Custom domains targeting
the old VM must be rebound. The committed manifest is preserved byte-for-byte.
If `[resources]` is omitted, replacement retains the existing resource shape.

If replacement fails, fix the reported cause and retry
`ccp compute deploy --yes` from the same checkout. Keep
`cluster.toml`, `.env`, the link and the recovery record while recovering.
Deploy resumes any unfinished replacement. A retry first looks
for an already accepted service under the original name; it can recover the
link after a lost response without deleting that service or creating a duplicate.
Both `ccp compute list` and `ccp compute get` show the backing VM's status once
the service lifecycle reaches `running`. A stopped VM appears as `stopped`, and
a missing VM observation appears as `unavailable`. Check the workload endpoint
to verify application readiness. A failed
server-side image pull or capacity check after deletion means the old guest is
already gone; retry can recreate it, but cannot restore its disk contents.

If an image pull fails, check the image and registry access before retrying.
Keep the local link and inspect the service after an interrupted deployment.
Wait for the service to reach `running` before using logs, exec, redeploy or restart.

### Private networking

An always-on service may join an organization-scoped private network by adding
the following block to `cluster.toml`:

```toml
[service]
internal_port = 8080
always_on = true

[network]
name = "backend"
```

The network is created automatically on first deploy. Members can reach one
another across VM nodes at `<service>.backend.internal`; services outside the
network cannot resolve or connect to that private address. Network and service
names must be lowercase DNS labels. Private networking currently requires
`always_on = true`, is immutable for an existing service, and does not change
its public `<name>.clusterbase.dev` route. A Serverless App attached to this same
network can fetch `http://<service>.backend.internal:<internal_port>` without
binding the service individually. HTTPS requires a backend certificate trusted
by the runtime and valid for that private hostname. Listen on the guest interface,
not only loopback.

A checkout with a `cluster.toml` but no link — a fresh clone, or CI — attaches
on deploy: ccp looks the name up in the org and redeploys that service, and
only creates one when the name is free (confirmed interactively, auto-yes with
`-y`). `--name` overrides the committed name for that deploy and is **not**
written back, so it stays per-environment; `--port` is recorded, because the
port is part of what to run rather than which environment this is. Headless on a multi-org
account this uses a saved default, `--org-id`, or `CCP_ORG_ID`; organization
identity is not committed.

**A redeploy needs a `cluster.toml` that describes the service.** With a link
but no committed description — the file deleted, on a branch without it, or
`--service-id` in a bare directory — `env`, `[binary].args` and `[health]` have
no source of truth here, and the API applies them as full mirrors (a missing
key clears the value server-side). So ccp refuses rather than guessing, and
tells you to pass `--image`/`--binary` (which change only the source) or to run
`ccp compute restart`. `--env` on its own is refused for the same reason: it is
one layer of the `.env` < `[env]` < `--env` merge, not a standalone edit.

Bind the app to `0.0.0.0` or `[::]`, not `127.0.0.1`. The public proxy runs
outside the VM network namespace and cannot reach loopback-only listeners.

Env merge order for deploy is:

```text
.env < cluster.toml [env] < --env KEY=VALUE
```

Removing a key from all three sources clears it server-side on the next deploy.

### Manage

```sh
ccp compute list [--org-id O]       # alias: ls
ccp compute get [SERVICE_ID|NAME]
ccp compute logs [SERVICE_ID|NAME] [-n TAIL]
ccp compute exec [SERVICE_ID|NAME] [--timeout-ms MS] -- <CMD> [ARGS...]
ccp compute restart [SERVICE_ID|NAME]
ccp compute delete [SERVICE_ID|NAME] [-y]
```

Omit the service argument to use the current checkout’s Compute link.
In an unlinked checkout, a terminal offers service selection.
For an unlinked CI job, pass the service ID or name explicitly.

Use a literal `--` before the command in `ccp compute exec`.
Checking status shows configuration and deployment history without waking the VM.

Auto-pause is transparent for deploy, logs, exec, and restart paths that
need the VM awake. `--always-on` only applies at first deploy.
After funding an account whose VM was paused by Billing, run
`ccp compute restart SERVICE_ID` or redeploy with the same configuration.
If the account remains ineligible, the service stays paused with
`payment_required` (HTTP 402). Traffic, logs and exec cannot lift a billing pause.
Workload operations return `service_not_running` while initial deployment is
still pending; wait for deployment to finish before retrying.

`compute destroy` tears down the service, VM, and route, then deletes only the
local `.ccp/compute-link.json` deployment identity. It preserves `cluster.toml`
unchanged so `ccp compute deploy --yes` can recreate the service from the same
committed description. Local cleanup runs only when the destroyed service is
the one this directory is linked to. It requires `--yes` in headless mode.

### Health probes

`[health]` in `cluster.toml` opts into HTTP readiness checks. Without it, deploy
only checks that the service is listening on the configured TCP port.

### Custom domains

Use the VM ID from `ccp compute get`:

```sh
ccp domain link example.com --vm "<vm_id>:<port>"
```


Service lookup accepts an explicit UUID without reading project state. Names
resolve within the selected organization; otherwise the local compute link is
used before an interactive picker. A malformed compute link fails loudly,
including on `ccp compute ls`; fix the link or supply the organization explicitly
instead of relying on an ambient organization to hide invalid state.
