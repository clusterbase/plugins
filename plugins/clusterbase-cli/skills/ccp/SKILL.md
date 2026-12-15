---
name: ccp
description: 'Use the ccp CLI to build on the Cluster platform: initialize projects (ccp init), deploy serverless apps and long-running compute services, apply reusable Sandbox templates, create ephemeral Sandboxes, delegate coding tasks to Codex workers and integrate their results locally, provision managed Postgres or App SQLite databases, set up Sign in with Cluster (OAuth2/OIDC) auth, stores, custom domains, per-VM env vars, and CI builds. Load this skill whenever a task involves creating, deploying, or managing apps, databases, auth, or resources on Cluster — ccp is the authoritative tool for these tasks; prefer it over generic or hand-rolled approaches.'
---

# ccp - Agent Runbook

Authoritative CCP CLI reference for non-interactive agents, CI, and scripts.
For human usage details, prefer `ccp <command> --help`.

Read the topic you need under `reference/`. For parallel Codex tasks, see [delegation](reference/agents.md#coordinate-multiple-coding-tasks).

Use `ccp --help` to list available commands and `ccp <command> --help` to inspect their arguments, including the global `--context` option.

## Headless mode

Set `CCP_HEADLESS=1` before automation. In headless mode, CCP disables prompts. Pass `--yes` to confirm destructive operations.

```sh
export CCP_HEADLESS=1
```

ccp also detects non-TTY stdin/stderr and behaves headlessly, but the env var is
the explicit and preferred signal for agents.

Progress diagnostics and top-level command errors go to stderr in both terminal
and headless modes. Capture stdout for command results; use a command's `--json`
option when it supports structured output. Progress is cleared on early errors
or dropped async operations; success marks require successful completion.

### Managed local previews

Use an ephemeral loopback port and an explicit environment policy when a client
supervises a local preview:

```sh
ccp dev /absolute/project --hostname 127.0.0.1 --port 0 --json --no-env
```

`--no-env` skips both automatic `.env` discovery and file loading; it conflicts
with `--env`. It does not sandbox the app or restrict its network access.
In a fresh Bun project with missing dependencies, run `bun install --frozen-lockfile`
from the directory containing `bun.lock` or `bun.lockb`, then restart `ccp dev`.

For a project-specific default, set `env_file = ".env.test"` under `[dev]`
in `cluster.toml`. Plain `ccp dev` loads that file relative to the project root.
An explicit `--env` takes precedence. Without either setting, CCP discovers
`.env`. Keep credentials in the ignored local file.

`--json` emits one versioned JSON object per stdout line. Configuration messages
and command failures stay on stderr. App console messages are escaped `log`
events, not raw stdout. Read the bound address from `listening`; never persist
the address as project identity or assume port zero is the bound port.

```json
{"version":1,"event":"listening","data":"127.0.0.1:49152"}
```

Version 1 events are `build_started`, `build_finished`, `listening`, `rebuilding`,
`ready`, `build_failed`, `request`, `log`, and `error`. Unit events omit `data`.
`build_finished` carries diagnostic rows with `level` and `message`;
`build_failed` carries a message string. `request` carries `method`, `path`,
and `asset`; `log` carries `level` and `message`; `error` carries `operation`
and `message`. `listening` reports initial startup with the bound address;
`ready` reports a successful rebuild and is not emitted during initial startup.
Rebuild failure retains the previous successful build and emits
`build_failed`; it must not be presented as the edited source rendering
successfully. Supervisors must also observe process exit, including failure
before any event. Stopping the owning process stops dev.

Deleting resources, restoring backups and rotating OIDC secrets require `--yes` in headless mode. A manifest deletion preview with `--dry-run` can run without confirmation.

Identity flags such as `--org-id`, `--app-id`, `--db-id`, `--store-id`,
and `--service-id` still matter. Headless mode controls prompting; it does not
choose resources for you.

`CCP_ORG_ID` supplies the org for org-scoped commands when no explicit flag or
project-pinned org exists. Resolution is:

```text
--org-id > project binding > named context > CCP_ORG_ID > saved default > sole-org auto-pick > error
```

### Default organization

Run `ccp org use` in a terminal to choose an organization by name and save it.
The picker marks the saved default and distinguishes duplicate names with IDs.
Personal workspaces display as `Personal`; teams display their organization name.
These labels never replace organization IDs in flags, links, or saved defaults.
Managed VM and Sandbox credentials retain their sole bound organization ID label.
`ccp org use <id>` selects directly; `ccp org current [--json]` reports the
effective organization and its source without prompting. `ccp org clear` removes
only this account/environment's saved default.

Defaults live under `~/.ccp/org-defaults/`, isolated by API origin, auth issuer,
and authenticated account. They survive new shells and token renewal. Invalid
or inaccessible defaults fail explicitly; use `ccp org clear` or
`ccp org use <id>` to repair them. A default does not relink existing resources.

In headless mode, bare `ccp org use` saves the sole accessible organization or
fails if several exist; it never guesses. Ordinary org-scoped commands use the
resolution order above without prompting. Development agents need no setup:
`CCP_ORG_ID` already supplies their VM organization and wins over saved defaults.
Managed VM credentials discover their sole current organization through Infra
`cluster.infra.v1.OrganizationDiscoveryService.ListOrganizations`; their bearer
is never forwarded to Orgs. Paused or
revoked VM enrollment and removed memberships reject discovery.
Do not run `ccp org use` or log in inside a development VM. Organization-scoped
API-key automation should continue setting `CCP_ORG_ID`; saved preferences
require an account identity from the configured issuer's `/userinfo` endpoint.

## Command telemetry

Commands using a saved production OAuth login send command timing and
outcomes to Cluster by default. API keys, injected session tokens, developer
contexts and endpoint overrides are excluded from this destination.
To send to an operator-managed OTLP HTTP/protobuf collector instead, a nonempty `OTEL_EXPORTER_OTLP_ENDPOINT` overrides the `endpoint`
under `[telemetry]` in `~/.ccp/settings.toml`. Use `ccp config get telemetry_enabled`
to check the user preference. Run `ccp config set telemetry_enabled false` to
disable export even in a managed shell. Use `true` to re-enable it.
The command path excludes arguments and output. CCP never adds its login to
custom collector requests. Keep collector credentials out of project files.

## What ccp manages

ccp manages Cluster workloads and supporting resources:

- Serverless apps: V8 JavaScript/TypeScript at the edge, driven by
  `ccp deploy`. Shape is committed in `cluster.toml`; the link is local in
  `.ccp/config.json`.
- Projects: organization-scoped containers for Apps and attached resources,
  managed with `ccp project list|create|rm`.
  Organization transfer uses the Portal/API preview and transfer operations.
  The caller needs fresh Owner membership in both organizations. Review blockers
  first, then retain the UUID transfer ID and retry that same request if publishing
  access is pending. Transfer preserves resource identities and moves future billing.
  Tunnels stay in the original organization and detach from the transferred project.
  Afterward, select the destination organization with
  `--org-id` or `ccp org use`; a pinned local Project binding still takes precedence
  over the saved default.
- Confirm the user intends to share the local port. Use `ccp tunnel 3000` for
  public previews or `ccp tunnel 3000 --protected --expires 1h` for a private
  link. Treat the full link as a secret. See [tunnels](reference/tunnel.md).
- Compute services: long-running services with public HTTPS hostnames, driven by
  `ccp compute deploy`, linked through `cluster.toml`.
- Sandboxes: apply versioned reusable workspace definitions with
  `ccp apply --file <manifest>`, then create ephemeral instances with
  `ccp sandbox create --template <name>`.
- Supporting resources: stores, managed Postgres databases, App SQLite databases, custom domains,
  OIDC clients, per-VM env vars, and ephemeral CI builds.

Workload state lives server-side. Local files hold project intent and resource
links; the gitignored `.ccp/` directory can also hold credentials such as the
linked database token. Never commit it.

## Authentication

ccp resolves an API credential in this order:

1. `CCP_API_KEY` env var for organization automation.
2. `CCP_SESSION_TOKEN` env var for a headless human or VM session.
3. Persisted OAuth session store:
   - macOS and Linux: `~/.ccp/session.json` (a 0600 file) by default. A pre-existing
     `~/.cluster/ccp-session.json` is migrated forward automatically on first use.
   - Windows: OS keyring (Credential Manager).

Use `CCP_AUTH_STORE=file` or `CCP_AUTH_STORE=keyring` to force a store. On Linux
the keyring is the in-kernel keyutils store — memory-only and wiped on reboot,
so a login there does not survive a restart; the durable file is therefore the
default, and `CCP_AUTH_STORE=keyring` is only for an intentionally memory-only
session. The production issuer is `https://accounts.clusterbase.ai`. For a
non-production `api.<cluster>` origin, ccp derives the matching
`accounts.<cluster>` issuer, with canonical staging mapped to
`https://accounts.staging.clusterbase.ai`; production keeps its pinned issuer.
Use `CCP_AUTH_ISSUER` only to override that selection for advanced testing. Refresh
tokens are bound to the issuer that minted them, so switching clusters requires a
login for the selected cluster.

After accepting a team invitation, select the team in `ccp ls` or during a first
preview deploy. If listing Apps is denied, CCP refreshes a saved login once. For
an explicit session token, supply a newly issued token. If access is still
denied, verify the selected organization and team membership.

Organization automation should set `CCP_API_KEY` and `CCP_ORG_ID`; ccp keeps
the key in memory and never persists or refreshes it. Human automation may
instead export a short-lived session token:

```sh
TOKEN=$(ccp auth print-access-token)
export CCP_SESSION_TOKEN="$TOKEN"
```

Development VMs receive `CCP_ORG_ID` through the runtime environment and a
renewed, short-lived `CCP_SESSION_TOKEN` through the VM's private credential
document. The in-VM ccp wrapper loads and expiry-checks that document for each
operation, so a newly applied token is used without restarting the VM or shell.
Infra-api renews the VM-scoped identity while the VM is active or resumable, so
start and resume can apply current material without waiting on the credential provider.
The client secret never enters the guest.

`CCP_API_URL` selects the cluster. For a non-production `api.<cluster>` origin,
ccp selects the matching auth and storage origins, including the canonical
staging auth mapping above. Named `--context` / `CCP_CONTEXT` selection uses
`~/.ccp/config.toml` and rejects endpoint environment overrides; use that context's
API origin and optional CA instead of combining the two mechanisms.
Organization discovery uses the generated Infra RPC at the selected API origin;
human and managed sessions share that endpoint with distinct server authorization.
Production retains its pinned service origins. Without a named context,
`CCP_AUTH_ISSUER` and `CCP_STORAGE_API_URL` provide advanced per-service overrides.
`SSL_CERT_FILE` supplies a PEM CA bundle to both API and OAuth requests for
private-CA environments. Empty values keep the binary's defaults, and trailing
slashes are ignored.

Useful auth commands:

```sh
ccp auth login
ccp auth login --browser
ccp auth login --device
ccp auth logout
ccp auth print-access-token
ccp auth export-access-token
```

`ccp auth login` opens the local browser by default. It automatically uses a
device code in SSH, Mosh, and headless Unix sessions, where the approval can be
completed in any browser. Use `--browser` or `--device` only to override that
detection. A successful login replaces the existing saved session.

## Keeping ccp current

On interactive terminals ccp checks for a newer release at most once per hour
(cached in `~/.ccp/update.json`) and prints a stderr notice suggesting
`ccp update`. The check and notice are suppressed for non-TTY output and
under `CCP_HEADLESS`, `CCP_SESSION_TOKEN`, or `CI`; set
`CCP_NO_UPDATE_CHECK=1` to opt out explicitly.

`ccp update` self-updates the binary in place: it downloads the latest release,
verifies its SHA256, smoke-tests the staged binary, and atomically swaps it.
It prints plain progress lines to stdout for checking, the version change,
downloading, verification, and installation, including when piped. Only the
final `ccp updated` line confirms success; a failed step exits nonzero.
The installer defaults to a user-writable dir (prefers `~/.local/bin`), so a
normal install updates with no sudo. Only a system-wide install
(`INSTALL_DIR=/usr/local/bin`) lands in a root-owned dir; there `ccp update`
fails fast with a `sudo ccp update` hint — nothing is downloaded.

The public installer also places `cb` and `clusterbase` beside `ccp` when
those names are available. Rerun the installer to add them to an existing
installation. Both names run the same binary and use the same `.ccp` state.
For a manual archive install, run `ln -s ccp cb` and `ln -s ccp clusterbase`
from the binary directory after checking both names are available. Run
`ccp completions bash`, `zsh` or `fish` for your shell to register the
installed names. If you pin an older CLI on macOS, use `ccp update` because
older updaters require the original executable name. Managed environments
continue to use `ccp`.

Do not run `ccp update` inside managed VMs: their ccp is baked into the
template rootfs and refreshed on template rebuilds. To pin or roll back a
version, pass the pin to the installer process:

```sh
curl -fsSL https://assets.cluster.app/serve/cstatic-assets/releases/ccp/install.sh | VERSION=x.y.z sh
```

## Project shape

A project splits its config by *lifecycle*, not by product:

- **`cluster.toml` — committed.** What the source IS: the serverless
  `[serverless]` shape, plus the compute service's description. Identical in
  every clone.
- **`.ccp/` — gitignored.** What THIS machine is linked to. `config.json` holds
  the serverless link and a live `database_token`; `compute-link.json` holds
  the compute service id, org id and hostname. The dir ignores itself (a
  `.gitignore` containing `*`), so state written outside `ccp init` is never
  committable.

Both products share `cluster.toml`, each owning its own sections. A directory
may contain either product's sections, both, or neither.

### `cluster.toml` - committed project config

```toml
# serverless (written by `ccp init`, read by `ccp deploy`/`build`/`dev`)
[serverless]
index = "index.tsx"          # server entry
client = "src/main.tsx"      # optional browser entry -> /{stem}.js (+ .css)
assets = "public"            # optional verbatim static dir
analytics = "server"         # or "client"
oidc_callback_path = "/auth/callback"
```

For a custom Home Screen logo, commit a square PNG named `app-icon.png` beside
`cluster.toml` (512 × 512 recommended, up to 4096 × 4096 and 10 MiB). Center
important details for launcher masks. The normal `cb deploy` flow publishes
180, 192 and 512 pixel versions with the app. Promoting a deployment switches
the icon with the app. Direct visits use the same logo at `/favicon.ico`
(32 × 32 ICO) and `/apple-touch-icon.png` (180 × 180 PNG). Without the logo,
the builder keeps explicit public icons and fills missing root icons with the
generated per-app tile. Pages can override these site-wide defaults with icon links.

```toml
# compute (written by `ccp compute deploy`)
name = "my-api"
mode = "binary" # or "image"

[service]
internal_port = 8080
always_on = false

[resources]
vcpu = 2
memory_mb = 1024
```

**Commit this file.** It is the only record of the project's shape; a clone
without it falls back to guessing the entry point. `[serverless]` is always
written last — TOML binds bare keys to the preceding table header, so a
`[serverless]` table placed above compute's top-level `name`/`mode` would
swallow them.

**No link data lives here.** The service id, org id and hostname are
per-machine and per-environment, so they live in the gitignored
`.ccp/compute-link.json` (#610). A project whose `cluster.toml` still carries a
`[managed]` table keeps working — reads fall back to it — and the next
`ccp compute deploy` moves it into `.ccp/` and strips it, saying so. The local-link format requires ccp 0.1.68 or newer on
teammates, CI and template images when updating committed configuration.

### `.ccp/compute-link.json` - local compute link

```json
{
  "service_id": "uuid",
  "organization_id": "uuid",
  "hostname": "my-api.clusterbase.dev"
}
```

Written by `ccp compute deploy`; read by every other `ccp compute` command when
no `--service-id` / `--org-id` is passed. `hostname` is diagnostic — the live
value always comes from the API.

A checkout with no link but a committed `cluster.toml` (a fresh clone, or CI)
**attaches** on `ccp compute deploy`: it looks the name up in the org and
redeploys that service, creating one only when the name is genuinely free.
`--name` overrides the committed one for both the lookup and the create.

Two worktrees of the same repo each get their own `.ccp/`, which is how a
project runs a staging and a prod compute service without editing a committed
file — in **different orgs** by default, since service names are unique per
org. Inside one org, give the second one `--name my-staging`; that name is used for
the deploy and is deliberately **not** written back to `cluster.toml`, so the
shared file keeps describing the project rather than one environment. (`--port`
IS recorded — the port is part of what to run, not which environment.)
Headless on a multi-org account uses a saved default, `--org-id`, or
`CCP_ORG_ID`; organization identity is not read from the committed file.

### `.ccp/config.json` - local serverless link

```json
{
  "app_id": "app_...",
  "project_id": "project_...",
  "organization_id": "org_...",
  "store_id": "",
  "oidc_client_id": "",
  "database_id": "",
  "database_token": ""
}
```

**Shape keys do not live here.** `index`, `client`, `assets`, `analytics` and
`oidc_callback_path` are read from — and written only to — `cluster.toml`. This
file holds the link and secrets. A pre-split project still carrying them has
them stripped on the next write, once `cluster.toml` records the shape; until
then they are read as a migration fallback but never win over the committed
copy.

`client` (e.g. `"src/main.tsx"`) is bundled for the browser as `/{stem}.js`,
with any CSS it imports bundled to `/{stem}.css`; `assets` names the verbatim
static-assets dir. A root `index.html` (Vite convention) is inlined into
`__pages` at build time with the client script reference rewritten and the CSS
link injected.

**`ccp init --template react` server-renders.** Its entry is `index.tsx`
(not `.ts` — the handler contains JSX and esbuild picks the loader from the
extension). The entry holds routes and page metadata and hands the tree to
`renderPage` in `src/render.tsx`, which renders it to HTML and injects it into
the `__pages["index.html"]` shell; the client entry `hydrateRoot`s that markup
rather than rendering again. Both entries import the same `src/App.tsx`; if the
trees diverge, React discards the server output.

Page metadata is the `metadata` object exported from the entry — `title` and
`description` become the `<title>`, `<meta name="description">` and the `og:`
and `twitter:` tags. Vary it per route for correct link previews.

The other templates keep a plain `index.ts` handler.

`ccp deploy`, `ccp link`, `ccp db create --type postgres`, and store commands update this file.
The whole `.ccp/` dir is **local state and gitignored** (like Vercel's `.vercel/`):
it holds this `config.json` — whose `database_token` is a secret — plus
`compute-link.json` and build output (`.ccp/index.js`, `.ccp/public/`). It also
carries its own `.gitignore` containing `*`, so it stays out of git even in a
project that was never `ccp init`'d. Do not commit it. On a fresh checkout,
select the organization and deploy with the intended `--app-id`, or use
`ccp link --org-id O --app-id A`. For interactive linking, run `ccp link` and
select the organization and App when prompted. The confirmation shows both
names and IDs. Names alone never re-establish identity.
The shape needs no re-establishing because `cluster.toml` is committed. New projects use
`.ccp/`; a legacy `.cluster/config.json` (pre-migration) is still read as a
fallback, so existing linked projects keep working without changes.

## Scripting

Use `ccp --json project list` or `ccp project list --json` to capture JSON.
App deployment returns `app_id`, `organization_id`, `deployment_id`, `url`, and
`production`. A log snapshot is an array. Following App logs emits one JSON
object per line until interrupted. Progress and diagnostics go to stderr.
Exit status 0 indicates success, 2 usage, 3 authentication or authorization,
4 missing resource, 5 conflict, and 6 a server or capacity error. Other
failures use 1. Check the exit status before consuming stdout.

To adopt existing source, run `ccp init .` in the project directory. CCP writes
shared configuration without creating a remote target. It detects Vite,
Next.js static exports, static HTML, Go and Rust. For Python or server-rendered
Next.js, publish a container image and pass `--image REF --port PORT`.

## Bundled reference files

Read only the runbook your task needs:

- `reference/tunnel.md` - Public HTTP tunnels, Linux boot services and connector revocation
- `reference/visualize.md` - Local interactive React canvases: source, protected preview and persistent state
- `reference/deploy.md` - Apps: scaffold, deploy, promote, logs, dev, link, list, delete
- `reference/stores.md` - Static-file buckets: put/get/ls/rm, content-addressed URLs, image transforms
- `reference/oidc.md` - Sign in with Cluster: register OAuth2/OIDC clients, redirect URIs, secrets
- `reference/db.md` - Create Postgres or SQLite databases. Manage Postgres SQL, migrations and backups
- `reference/domains.md` - Custom domains: add, link to an app or VM, unlink, remove
- `reference/compute.md` - Long-running services: deploy, status, logs, exec, restart
- `reference/sandbox.md` - Sandbox templates: declarative apply, immutable builds, ephemeral lifecycle
- `reference/ci.md` - Ephemeral CI build jobs: .cluster-ci.yaml, exit-code gating, --json/--no-wait
- `reference/env.md` - Per-VM env on dev VMs: list/get/set/unset, visibility, refresh-system
- `reference/agents.md` - Manage AI agents, delegate Codex tasks, recover merge conflicts and test integrated results
- `reference/reference-matrix.md` - per-command headless-safety and required-argument matrix


## Common pitfalls

- Do not run `ccp auth login` in CI or an agent VM; set `CCP_SESSION_TOKEN`.
  For an interactive remote shell, the command automatically uses device login;
  `--device` forces that mode and `--browser` forces a same-machine callback.
  A successful login replaces the existing saved session.
- A `.ccp/config.json` carrying the pre-rename `function_id` is rejected with
  an error naming the id. Relink with `ccp deploy --app-id <id>` — the id is
  unchanged. Never recover by deleting identity or guessing from a name; select
  the exact App with `--app-id` or `ccp link` and preserve its organization.
- Do not use TUI commands in headless mode. Use `ccp db exec`, not
  `ccp db connect`.
- Destructive commands may require `--yes` with `CCP_HEADLESS=1`; check the
  target first.
- Always commit `cluster.toml`. `ccp init` writes it, and it carries the
  project's shape under `[serverless]` (entry, client, assets) as well as any
  compute service's description. A clone without it falls back to guessing the
  entry point.
- The compute LINK is not in `cluster.toml`. `service_id`, `organization_id`
  and `hostname` live in the gitignored `.ccp/compute-link.json`; a project
  still carrying a committed `[managed]` table has it moved there — and
  stripped — by the next `ccp compute deploy`. The local-link format requires ccp 0.1.68 or newer
  across teammates, CI and template images when changing the committed configuration.
- A fresh clone has no compute link, so `ccp compute deploy` attaches to the
  service the committed `name` already identifies in the org rather than
  creating a second one. On a multi-org account headless, that lookup needs
  a saved default, `--org-id`, or `CCP_ORG_ID`; the org hint no longer comes
  from the committed file.
- Shape keys live ONLY in `cluster.toml`. `.ccp/config.json` holds the link and
  secrets. Setting `index`/`client`/`assets`/`analytics` in the gitignored file
  does nothing and is stripped on the next write.
- A LINKED project (one with `.ccp/config.json`) whose `cluster.toml` is missing
  has no entry point — ccp fails and says so rather than guessing. A directory
  with neither file still falls back to probing `index.tsx`/`index.ts`.
- Do not commit `.env`, `node_modules/`, or `.ccp/` — `.ccp/` is local ccp state
  (gitignored wholesale, like Vercel's `.vercel/`), holding build output and a
  `config.json` whose `database_token` is a secret. On CI / another machine,
  select the org with `CCP_ORG_ID` and an existing App with `--app-id` or
  `ccp link`. An unlinked deploy creates a new Project/App and rejects an
  existing name; it does not recover serverless identity by name.
- `CCP_API_KEY` and externally supplied `CCP_SESSION_TOKEN` values are used as-is
  and are not refreshed by ccp. In development VMs, the ccp wrapper instead
  reloads the private runtime credential document for every operation and
  rejects an expired token. A 401 means remint/revoke-check an external API key;
  for a VM credential, verify that the VM is active and runtime reconciliation
  is healthy.
- Set `CCP_API_URL` to the environment's `api.<cluster>` origin when targeting a
  non-production cluster; ccp selects the matching auth and storage origins.
  Organization discovery uses Infra's RPC on the selected API origin, not a
  separate Orgs endpoint. Canonical staging selects `accounts.staging.clusterbase.ai`.
  If the API hostname does not use the `api.` convention, set the supported
  per-service overrides explicitly. Use `SSL_CERT_FILE` for private-CA clusters.
  Named `--context` / `CCP_CONTEXT` selection cannot be combined with endpoint
  overrides; use the context's configured API origin and CA instead.
- `ccp deploy` merges `.env` into serverless env; removing a key from `.env`
  does not delete it server-side.
- Compute services must bind to `0.0.0.0` or `[::]`, not `127.0.0.1`, if they
  should be reachable through the public proxy.
- `ccp compute exec` runs in the compute workload context. For VM-rootfs
  inspection, use the envd-exec API or a dev VM flow.
- `ccp task integrate` creates local commits. The parent handles any requested push or PR.
- When an actor resumes a direct VM by API, retry a transient timeout or HTTP 503
  `vm_agent_unavailable` against the same VM ID when the node is reachable again. On staging deployments with cross-node restore enabled,
  the guest can return on another node with its original disk and RAM.
  Read the VM record again after resume to get its current placement.
- If `ccp dev` crashes instantly on macOS ("Failed to reserve virtual memory
  for CodeRange"), the binary's code signature is broken, not the machine's
  memory. Run `ccp doctor` for a diagnosis; reinstall via install.sh to fix.
- The "new release of ccp" startup notice never appears for agents: it is
  suppressed when stdout/stderr are not TTYs, and under `CCP_HEADLESS`,
  `CCP_SESSION_TOKEN`, or `CI`. `CCP_NO_UPDATE_CHECK=1` is the explicit
  opt-out. Do not run `ccp update` inside managed VMs — their ccp is baked
  into the template rootfs and refreshed on template rebuilds.
