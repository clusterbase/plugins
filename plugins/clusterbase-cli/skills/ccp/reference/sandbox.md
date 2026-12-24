# Sandboxes

Use `ccp sandbox create --root-disk-gib N` to request a capacity supported by the selected template or published environment. The size applies at creation.

A ready creation response describes the completed creation operation. An accepted,
pending response retains the stable ID for observation and cleanup. A concurrent
later pause or deletion can change current state; use a fresh status read when
you need the Sandbox's current state.

When creation returns a pending ID under provisioning load, observe that same ID
instead of submitting another creation. Replayable creations resume automatically
when capacity becomes available. Request-only launches can reject overload with
`sandbox_provisioning_busy` (gRPC ResourceExhausted / HTTP 503) before creating an
intent; retry that rejection with backoff. An interrupted launch can instead
return its cleanup identity: inspect its current state, because `destroying` or
`deleted` does not mean the launch will be replayed.

Sandbox deletion is durable and asynchronous. A successful HTTP DELETE or native
`DeleteSandbox` response with `status: destroying` means Infra accepted cleanup;
it does not mean the guest has stopped or capacity has been released. Observe the
same Sandbox until `deleted` when you need completion confirmation. Repeated
DELETE calls do not accelerate cleanup or create another deletion generation.
Infra continues cleanup after the client disconnects or the API restarts. A
temporary admission failure returns `sandbox_unavailable` (HTTP 503 / gRPC
Unavailable); retry that request with backoff. Never treat acceptance as proof
that a replacement of equal size can already be allocated.

VM-issued sessions can include `CCP_API_URL` and `CCP_STORAGE_API_URL`.
Organization discovery uses the authenticated Infra RPC at the API endpoint. Keep these platform-selected endpoints with the session
token and `CCP_ORG_ID`; the API and Storage targets are configured together.
Workspace synchronization and initial archive downloads use the guest-facing
Storage endpoint supplied by Infra.

New `development` Sandboxes pause after 15 minutes without tool or proxy activity.
The next agent tool or guest execution resumes the same VM, preserving saved files,
uncommitted Git work and guest processes. Compute billing stops while paused and
resumes when the VM runs again. A detached process alone is not an activity signal;
keep polling work that needs to continue running.

If guest execution reports `node activity demand capacity exhausted`, let active
requests or streams finish, reduce concurrent guest work, and retry against the
same Sandbox. Creating a replacement Sandbox does not resolve node saturation.

After an offline interruption, the next tool request preserves the guest state
and checks billing before resuming. A payment rejection leaves the guest paused.

Idle pause does not extend the Sandbox's expiration time. Expiration still deletes
the Sandbox and its local work. Existing Sandboxes retain the idle policy recorded
when they were created; this default does not rewrite their launch receipts.

Apply a versioned, organization-scoped reusable Sandbox template:

```sh
ccp apply --file sandbox.yaml --org-id "$CCP_ORG_ID"
```

Infra reconciles the stable template identity and admits one immutable build
for its exact recipe. Reapplying an unchanged manifest reuses the same template
and ready or in-progress build. Use `--dry-run` to plan the same reconciliation
without writing a template or build. Add `--wait` to observe that exact build until
it is ready (up to 30 minutes). Progress goes to stderr; `--json` returns the apply
receipt with the final ready status. Build failure, cancellation, timeout, or a
status-request error exits nonzero. Stopping the CLI does not cancel the build.
`--wait` is only supported for SandboxTemplate manifests and conflicts with
`--dry-run`.

## Interactive terminals

Use a local Unix terminal and a ready Sandbox. The guest needs the chosen program installed and authenticated. Start one of these commands, replacing the program as needed.

```sh
ccp sandbox shell "$SANDBOX_ID"
ccp sandbox exec -it "$SANDBOX_ID" -- codex
ccp sandbox exec -it "$SANDBOX_ID" -- claude
```

The default working directory is `/workspace`. Set `--cwd` before `--` to change it. For scripts, use `ccp sandbox exec "$SANDBOX_ID" -- git status` to buffer output and return the remote exit status. Pass arguments separately.

Ctrl+] detaches and leaves the process running. Ctrl+C goes to the guest. Only one controller can attach at a time. Attachments last up to one hour, with no scrollback replay. After a disconnect, list sessions before starting another program.

```sh
ccp sandbox sessions "$SANDBOX_ID" --json
ccp sandbox attach "$SANDBOX_ID" "$SESSION_ID"
```

Use `ccp sandbox kill "$SANDBOX_ID" "$SESSION_ID"` to stop one terminal. Use `ccp sandbox pause "$SANDBOX_ID"` to suspend the entire guest and `ccp sandbox wake "$SANDBOX_ID"` to resume it. Terminal commands including listing can wake a paused guest and resume billing.

## Manifest

```yaml
apiVersion: sandboxes.clusterbase.ai/v1
kind: SandboxTemplate
metadata:
  name: python-tools
spec:
  base: debian
  resources:
    vcpu: 2
    memory_mb: 1024
  packages:
    apt: [jq, python3, python3-venv]
  ports:
    - name: cdp
      port: 9222
      protocol: websocket
  steps:
    - run: |
        python3 -m venv /opt/python
        /opt/python/bin/pip install cowsay==6.1
        mkdir -p /workspace
        touch /workspace/ready
```

`metadata.name` is the stable organization-scoped template identity. Resources
are required as one supported `vcpu` and `memory_mb` pair. `base` is exactly one
of `debian`, `alpine`, `development`, `browser`, or `desktop`; Infra resolves
it to a committed immutable system build. Debian supports only `apt` and Alpine
only `apk`. The managed-agent bases (`development`, `browser`, `desktop`) keep
their preinstalled tools and accept `apt`, `pip`, `npm`, `cargo`, `gem`, and
`go` lists, but not `apk`. Language runtimes are not preinstalled on the
minimal `debian`/`alpine` bases: add needed runtimes through OS packages and
install language dependencies in the run step. A build on `development` or
`desktop` that declares no ports inherits the base's idle-pause policy and
ports; declaring any ports replaces the base list. The retired `ubuntu` base
is not accepted. Incompatible package managers are rejected before build
admission. Changing the base,
resources, packages, ports, or run step admits a new immutable build; existing
builds are never mutated.

Named ports are private immutable metadata. A declaration has a unique DNS-label
name, a unique guest port, and a protocol of `http` or `websocket`; at most eight
may be declared. The template's boot setup must start the service and bind it to
the guest interface. A running Sandbox publishes declared ports behind
authenticated HTTPS or WSS routes. Raw VM addresses and arbitrary undeclared
ports remain private.

Create short-lived access to one declared service:

```sh
ccp sandbox connect sbx_... cdp --ttl 5m
ccp sandbox connect sbx_... cdp --ttl 5m --json
```

The response keeps the endpoint and opaque bearer token separate. HTTPS and
WebSocket clients attach `Authorization: Bearer <token>` to the request or
Upgrade; the token is scoped to that Sandbox and service for at most one hour
and never beyond a bounded Sandbox TTL. `--json` is the stable automation contract
with `endpoint`, `token`, and `expires_at` fields; the token is never embedded
in the URL.

The graphical desktop is a native system template, composed by cOS on Debian. Managed products
create it with the stable `desktop` system identity; it does not require an
organization-owned manifest or custom build.

Once a desktop Sandbox exists, open its read-only noVNC view without copying a
bearer into a browser URL:

```sh
ccp sandbox desktop sbx_... --ttl 20m
```

The command opens a token-free `127.0.0.1` URL and remains in the foreground.
The guest VNC server enforces view-only access; browser settings cannot enable
pointer, keyboard, or clipboard input on this transport.
It injects the scoped `desktop` service bearer into upstream HTTPS and WSS
requests, rejects cross-origin browser access, and closes on Ctrl-C or access
expiry. Raw VNC is not published; it remains loopback-only inside the guest.
Use `ccp sandbox connect` for non-browser automation that can set an
`Authorization` header itself.

First-party browser and native desktop clients may connect directly without a
local CCP tunnel by passing these WebSocket subprotocols in this exact order:

```text
binary, bearer.sbxt_<base64url>
```

The server selects only `binary`; it never echoes the bearer protocol. Browser
clients must run from an HTTPS Origin allowed by the target environment. Native
clients may omit Origin. Keep the bearer in memory, never put it in a URL or
persistent browser storage, and obtain a new capability after expiry. Clients
that can set request headers may continue to use `Authorization: Bearer
<token>`; if both forms are present, Authorization is authoritative.

In environments with desktop recovery enabled, reconnect the read-only
WebSocket at its original hostname using the unexpired viewer grant. When
the source node is offline or has released the local copy under disk pressure,
the first connection can take longer while the Sandbox restores its verified
snapshot on the configured recovery node.

The separate `desktop-control` transport cannot be opened with `ccp sandbox
connect` or `ccp sandbox desktop`. Its guest services are stopped by default.
An organization member or an authenticated trusted service may acquire the
current lease with `POST /api/v1/sandboxes/{sandbox_id}/desktop-control`.
The request supplies a fresh `sbxcl_<uuid>` lease ID, a fresh 256-bit
`sbxt_<base64url>` bearer, and `ttl_seconds` from 10 through 900. A successful
response returns that lease ID, its monotonically increasing `fence`, the WSS
`endpoint`, the bearer, and `expires_at` with `Cache-Control: no-store`.
Infra persists only the bearer digest; callers must retain the returned
capability while they hold control.

Renewal uses `PATCH` on the same path with `lease_id`, `fence`, and a new
`ttl_seconds`; release uses `DELETE` with `lease_id` and `fence`. A stale lease
or fence cannot renew or release its replacement. While the lease is active,
AgentGateway and envd both reject model `ComputerAct` input. Release, expiry,
or Sandbox deletion revokes authorization, closes existing control WebSockets,
stops the guest control services, and invalidates the model's current frame, so
automation must obtain a fresh observation before acting again. CCP's desktop
command remains view-only throughout.

Supported resource pairs are `1/256`, `1/512`, `2/1024`, `4/2048`, and
`4/4096`, expressed as vCPU/MiB. Build execution, publication, scheduling, and
every Sandbox launch use the exact pair snapshotted by that build.

Keep manifests commit-safe. Unknown fields are rejected, including plaintext
`secrets` or `env` blocks and mutable `templateId`, `templateBuildId`, `vmId`,
or `sandboxId` fields. Build and runtime identities are server-derived.

Ephemeral creation is a separate lifecycle operation that launches the applied
template's current exact ready build:

```sh
ccp sandbox create --template python-tools --ttl 15m --org-id "$CCP_ORG_ID"
```

`--ttl` defaults to `15m` and accepts whole-second human durations from `1m`
through `24h`. Every invocation creates a distinct Sandbox while reusing the
same immutable build. Applying desired template state never launches a Sandbox.

Creation fails with `template_not_found` when the active organization-scoped
name does not exist and `template_not_ready` while its current recipe has no
ready build. Wait for the applied build to publish, then retry the create. A request pinned to
an older ready build fails with `template_changed` if the current definition or
build changes before admission. Creation and artifact retirement share an atomic
consumer reference, so an admitted Sandbox keeps its exact build protected.
Environment and workspace launch options follow the validated system base used
by the custom build; minimal Debian and Alpine bases do not support workspace
attachment.

Creation returns HTTP 503 `node_capacity_exhausted` when placement or node
admission explicitly rejects capacity. The rejected intent enters owned cleanup,
including durable reconciliation if node deletion is temporarily unavailable.
After an admission rejection, placement attempts a bounded refresh of that node's
capacity before returning. Retry a new create with backoff; do not treat this rejection as a
pending Sandbox. Lost or ambiguous RPC replies still return pending creation
and retain their stable ID for observation and cleanup.

## Published execution environment revisions

Use the generated `cluster.infra.v1.EnvironmentRevisionsService` client with an
organization member's bearer token in RPC metadata. Native gRPC serves CLI and
service callers; browsers use the same schema over gRPC-Web. There is no REST
registry. Infra owns the schema in `proto/cluster/infra/v1/environments.proto`.

`PublishEnvironmentRevision` accepts `organization_id`, display `name`,
`template_name` and exact ready `template_build_id`. Optional `setup` contains
`script`, absolute `directory` and `timeout_seconds` (1–3600). Scripts are limited
to 16 KiB; do not embed credentials. Repository selections, secret bindings and
session inputs belong to execution, not the revision.

`ListEnvironmentRevisions` returns active revisions with optional `limit`
(default 50; explicit zero returns an empty page; maximum 100) and `offset`.
`GetEnvironmentRevision` inspects an exact `revision_id`, including `archived_at`;
`ArchiveEnvironmentRevision` archives it idempotently. Active revisions retain
their exact template artifacts. Archive the revisions and remove live Sandbox
consumers before retiring an image. Template edits never rewrite saved revisions.

Publication requires a desktop-derived custom template with its private desktop
and desktop-control WebSocket ports. Incompatible, unready and changed selections
return `FAILED_PRECONDITION`. Typed environment error details are packed into
`google.rpc.Status` in `grpc-status-details-bin`. Set an RPC deadline; the server
caps each operation at ten seconds.

The registry saves execution configuration. To provision a separate Sandbox from
its pinned image, use:

```sh
ccp sandbox create --environment-revision envr_<id> --ttl 1h --org-id "$CCP_ORG_ID"
```

Choose exactly one of `--environment-revision` and `--template`. The native
`SandboxService.CreateSandbox` request uses the same exclusive template selector,
with `organization_id`, an explicit TTL of 60–86400 seconds, and no runtime-profile
override. The response echoes `environment_revision_id`; CCP verifies this pin
before displaying success. An archived or retired selection fails admission;
foreign or missing revisions are concealed. Existing Sandboxes retain their image
and revision after archive. Template edits do not change a published pin.

This provisions the machine; it does not start Build chat, run the revision's
setup script, or run CI. Execution consumers must inspect the revision, supply
their workspace inputs, and complete checkout/setup before starting agent work or
checks. Native Sandbox RPC callers can supply the existing checkout/mount inputs.
A pending response retains the Sandbox ID for inspection and cleanup. Do not retry
an ambiguous create automatically: each accepted request creates a new Sandbox.

## Read-only workspace files over HTTP

User clients can browse a running Sandbox with the normal Infra bearer token:

- `GET /api/v1/sandboxes/{sandbox_id}/files` lists the guest workspace root,
  `/workspace`. Pass `?path=` to open a cloned repository path, expand a project
  directory, or browse anywhere else beneath `/workspace`. The synced Storage
  folder is `/workspace/library-files`.
- `GET /api/v1/sandboxes/{sandbox_id}/files/content?path=...` reads text. URL-encode
  paths, including spaces. The response contains `path`, `content`, `size`, and
  `truncated`; the preview is limited to 1 MiB. Binary files return 415 and files
  above the guest input limit return 413.

Directory responses contain `path`, `entries` (`name`, `path`, `kind`, `size`),
and `truncated`. Hidden and ignored files are included and directories sort
first. These routes are confined to `/workspace`: after resolving `..` and
symlinks, any path outside it (for example runtime credentials, `/root`, `/run`
or `/proc`) returns `403 access_denied`, even though agent Shell and file tools
can reach the whole VM. Lost organization access also returns 403, missing paths
return 404, and a non-running Sandbox returns 409. These routes do not write,
rename, or delete files.

## CCP identity in managed Build workspaces

Build requests `ccp_credentials: true` in its user-authorized development-template
Sandbox create request. Enrollment is durable before VM work, and production
starts alongside workspace setup. Credential publication immediately signals
guest delivery; periodic workers are for renewal and recovery.

`POST /api/v1/sandboxes/{sandbox_id}/credentials/ccp` verifies acknowledged readiness
and can enroll an existing user-owned Sandbox. It returns `202 {"ready":false}`
while required delivery is pending and `200 {"ready":true}` after the exact
unexpired snapshot is acknowledged. Ready Sandboxes do not schedule renewal.
The operation resumes a paused Sandbox before checking delivery.

An arbitrary Sandbox is not enrolled by template name. The original creator must
still have organization membership; service billing attribution alone does not
permit enrollment. Do not bypass `clusta-credential-exec` or copy a developer token
when `ccp` reports `runtime_environment_unavailable`. Version/help commands do not
exercise credential readiness. Sandbox expiry/deletion withdraws credential
authority, and paused Sandboxes retain renewal for resume.

## Forge in development guests

Forge-enabled development images provide `forge` alongside `git` and `gh`.
Before guest use, the original creator must have a Forge actor and explicitly
request enrollment with ordinary user authentication:

- `POST /api/v1/sandboxes/{sandbox_id}/credentials/forge` for a Sandbox.
- `POST /api/v1/vms/{vm_id}/credentials/forge` for a direct VM.

Repeat the same request while it returns `202 {"ready":false}`; proceed after
`200 {"ready":true}` confirms acknowledged credential delivery. The caller must
still belong to the runtime's organization. A service identity or guest CCP
token cannot authorize enrollment. Runtime creation does not enroll Forge.

Inside a checkout with a GitHub origin, publish a separate Forge remote:

```sh
forge repo create my-project --remote forge
git push forge HEAD
git fetch forge
forge branch list
```

The GitHub origin and existing branch upstream remain unchanged. The managed
launcher loads the current renewable credential for each operation, including
Git helper calls. If it reports `runtime_environment_unavailable`, have the
creator check enrollment and delivery; never bypass the launcher or copy a
personal token into the VM. Version/help output does not prove readiness.

This workflow does not bind a Project to a Forge source, resolve its branch to
a commit, or automatically clone that source into a fresh VM. Those operations
require a separate Project source contract.

## Persistent Computers

Saved Computer environments first provision with a bounded deadline, save their
binding durably, then call `POST /api/v1/sandboxes/{id}/retain`.
`expires_at: null` means the Sandbox has no age-based expiry; direct system-template
API callers can also request this explicitly with `ttl_seconds: 0`.
They retain the desktop's 15-minute idle pause and resume the same memory and
disk on the next authorized operation. Temporary CLI template runs remain bounded.
Screen tokens and human-control leases remain short-lived and must be renewed.

To resume a Computer before unattended work instead of on its first tool call,
send `POST /api/v1/sandboxes/{sandbox_id}/wake` with no body and the same
authority guest execution needs. It resumes a paused or offline guest through
the normal billing check and returns `204` once the guest runs; on a running
guest it returns `204` and refreshes the idle timer. Allow several minutes for
a cold resume. An inaccessible or unknown Sandbox returns 404, a non-running
or expired one `409 sandbox_not_running`, and a billing-enforced pause
`402 payment_required`, leaving the guest paused.

After resume, credential-dependent operations return retryable
`runtime_environment_unavailable` until the exact desired environment generation
is acknowledged. Ordinary environment changes affect new processes; credential
wrappers resolve fresh documents for each operation. Do not cache credentials
from a prior shell or disable the generation fence to work around refresh delays.


### Custom builds and system base updates

A ready custom build retains its published operating system and rootfs size;
updating system templates does not require rebuilding it. Rebuild to pick up
changes to the base itself. Historical builds without an exact stored launch
receipt must be rebuilt once before they can launch.

## GitHub in development and desktop workspaces

User-owned development Sandboxes launched with workspace inputs (repositories,
environment variables, or Storage resources) use the creator's linked GitHub
identity for guest Git and `gh`. User-owned desktop Sandboxes receive the same
credential when their launch includes a GitHub HTTPS checkout, so `git fetch`
and `gh pr view` work from that checkout. Infra renews the protected credential
for later commands. Link GitHub before launch. Trusted service launches use
their explicit repository grant.

Git commit identity (login, name and email) may be cached for up to 60 seconds
per linked account and token. Token lookup remains current on every launch;
changing or disconnecting the linked account does not reuse its old credential.

This applies at workspace launch. Existing Sandboxes missing that document are
not enrolled by an API rollout; start a new Build workspace after rollout.
The direct-VM `refresh-system` endpoint does not expose Sandbox backing VMs.
Do not paste a token into chat or ordinary environment variables.

## Attach a Storage folder to an existing VM

`POST /api/v1/vms/{vm_id}/workspace` accepts `folder_id` and `template_id`.
Use the owning user's bearer token and a folder in the VM's organization;
the request cannot select another organization. A paused VM resumes before
attachment. The response includes `vm_id`, `folder_id`, `workspace_path`
(always `/workspace/library-files`) and `workspace_warning` (null on success).

This operation restarts workspace sync against the selected folder. It does
not unpack an archive over existing guest files. Repeating the same request
renews sync credentials without replaying the initial archive. A VM keeps one
folder for its lifetime: selecting a different folder than the one already
mounted returns `409 workspace_folder_already_mounted` and changes nothing;
create a new VM to use another folder. Treat a failed request as a failed
attachment; record the new binding only after success.

Direct-VM lifecycle, environment, guest, workspace and external-reference
operations return `404 vm_not_found` for Sandbox or custom-build backing VMs,
even to their creator. Use the Sandbox product operations for those VMs.

For a direct VM, `PUT /api/v1/vms/{vm_id}/external-ref` accepts a non-empty
`external_ref`. `GET /api/v1/vms/external/{external_ref}` returns the saved VM
record for that reference and owning user. Both require current organization
access and leave guest lifecycle state unchanged. References are metadata,
not unique IDs; if several of your direct VMs share a reference, lookup returns
the oldest one, with VM ID breaking a timestamp tie. Use the VM ID when an
exact machine is required.

## Git operations on an existing direct VM

Use the owning user's bearer token with `POST /api/v1/vms/{vm_id}/git/clone`,
`git/init`, `git/commit-push`, or `git/init-commit-push`. These operations resume
paused direct VMs and conceal private Sandbox/build backing VMs.

Clone takes `repo_url`, optional `working_dir`, `branch`, `checkout_sha`, `depth`
and `timeout`. Provider credentials are forwarded only to GitHub HTTPS remotes.
Relative `working_dir` values resolve beneath `/workspace`; absolute paths
outside `/workspace` are allowed as given. Clone without `working_dir` uses
`/workspace/<name>` from the repository URL; commit/push and init/commit/push
without `working_dir` use `/workspace/<repo_name>`. Init has no `repo_name`, so
it requires `working_dir`. Path errors are `400`:

- `missing_repo_path`: neither `working_dir` nor `repo_name` was given.
- `invalid_repo_path`: a relative path escapes `/workspace`, or the path is the
  `/workspace` root itself.
- `reserved_repo_path`: the path is under `library-files`, `scratch`, `inputs`
  or `uploads`, whether written relative or absolute.
- `repo_path_not_found`: init/commit/push checks the directory exists before
  creating a GitHub repository.

Init defaults to branch `main`. Commit/push accepts an explicit
`remote_url`, a saved repository link, or `repo_name` to create a GitHub repository.
Init/commit/push requires `repo_name`; created names have the `cluster-build-`
prefix. Both creation paths accept `private` and `description`.

A creation retry reuses its saved GitHub result. Changing privacy or description
for that same creation intent is a conflict. Guest Git execution is separate:
an empty commit still fails before remote mutation, and a creation receipt does
not mean the guest push completed. Check the operation result before continuing.

## Linked GitHub account

The account routes under `/api/v1/github` use the owning user's bearer token.
Complete GitHub OAuth before `POST /save-token` with `{"code":"..."}`; this
accepts an authorization code, never a provider token. `GET /status` reports the
linked identity and App installation. `GET /app-info` supplies the App
installation URL and OAuth client information; `GET /token-info` returns a token
preview, scopes, and user information.

List visible repositories with `GET /repos?page=1&per_page=30`, and branches with
`GET /repos/{owner}/{repo}/branches`. `POST /resolve-installation` takes
`{"repository":"owner/name"}` and requires the user to have access to that exact
App installation's repository. `POST /repositories/create` takes `name`, optional
`private` and `description`, and creates a `cluster-build-` repository under the
linked user. It does not attach the repository to a VM or push guest files.
`DELETE /disconnect` removes only this user's personal account link. It leaves
remote repositories and saved VM repository metadata intact.

## GitHub repository links on a direct VM

`POST /api/v1/vms/{vm_id}/github/create` takes `repo_name`, optional `private`
and `description`. It creates a `cluster-build-` repository and links its metadata
to the VM; it does not initialize or push a guest checkout. Retrying the same
creation reuses the provider result and link. Changed privacy or description
for the saved intent returns a conflict.

List links with `GET /api/v1/vms/{vm_id}/github/repos`. Delete one link with
`DELETE /api/v1/vms/{vm_id}/github/repos/{repo_id}`, or all links with
`DELETE /api/v1/vms/{vm_id}/github`. Unlinking removes metadata only: the remote
repository and guest files remain. These operations leave paused VMs paused and
conceal private Sandbox/build backing VMs.

## SSH keys and signed-URL uploads on a direct VM

`POST /api/v1/vms/{vm_id}/ssh/keys` takes `public_key` in OpenSSH public-key
format. Surrounding whitespace is accepted; malformed or multiline keys are
rejected before resume. The operation resumes a paused VM and installs the key
without duplicating an identical key.

`POST /api/v1/vms/{vm_id}/upload-files` takes `files`, an array of one to twenty
objects containing `url` and `filename`. Use HTTPS URLs. The guest downloads each
file into `/workspace/uploads` with a sanitized filename. Inspect `uploaded` and the
optional `failed` list: one failed download does not undo successful files.
These operations conceal private Sandbox/build backing VMs. Cancellation stops
remaining work; it does not roll back a key or file already installed.

Machine provisioning uses the configured `TRIGGER_CLIENT_ID` with a matching
Hydra client/subject and `managed-agents:vm-provision`. The API audience does
not grant service attribution. Human billing attribution does not authorize CCP
enrollment or access to another payer's Sandbox.

## Direct integrations

Sandbox HTTP/JSON and the public native `cluster.infra.v1.SandboxService` are
peer interfaces. CCP uses native RPCs for execution and wake. Pause uses HTTP. Creation may be accepted and
pending: save its stable ID for observation and cleanup. A later GET does not
reconstruct create-only launch metadata. Delete acceptance is distinct from
completed teardown. Do not automatically replay mutations or execution after a
timeout or lost reply; cancellation does not prove remote work was rolled back.
Desktop view tokens and human-control leases are separate capabilities.

Trusted service launches with a Storage folder can return a preparing workspace
receipt while the VM is running. Retain the receipt and observe the same Sandbox.
The Console shows workspace progress on the Sandbox list and detail pages. The
`workspace_sync` field reports counts and bytes verified. On a capacity failure
inspect `required_bytes`, `available_bytes`, `required_inodes`, and `available_inodes`.
Start execution after Sandbox status is `running` and workspace phase is `ready`.

### CCP transport and pending creation

`ccp sandbox create`, `ccp sandbox connect`, and the view grant obtained by
`ccp sandbox desktop` use the public native Sandbox gRPC service. The configured
API endpoint, bearer credentials, and TLS trust apply to these calls. Creation
has a 360-second deadline; access grants have a ten-second deadline. The desktop
tunnel retains HTTPS/WebSocket, and template apply/build operations retain HTTP.

Creation may print `Sandbox creation pending` with a stable Sandbox ID. Save that
ID for observation and cleanup; acceptance does not mean the guest is running.
A lost response or timeout does not prove rollback. CCP does not automatically
retry the mutation or fall back to HTTP. Production use of this client requires
the public Sandbox service and ingress to have been deployed first.

List Sandboxes with `ccp sandbox list --org-id "$CCP_ORG_ID" --json`. Delete a Sandbox in automation with `ccp sandbox delete "$SANDBOX_ID" --yes`.
