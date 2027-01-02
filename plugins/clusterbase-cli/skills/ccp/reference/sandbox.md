# Sandboxes

Run `ccp sandbox open` (alias `ccp sbx open`) in an interactive Linux or macOS terminal. The native launcher runs without Node.js or npm. CCP 0.1.120 uses Node.js 22+ or caches a verified runtime on first use. Herdr is optional with the built-in launcher. If `ccp sbx open --help` still requires Herdr, run `ccp update` or use the [v0.11.0 plugin](https://github.com/clusterbase/herdr-sandbox#install) with Node.js 22+ and npm. Inside Herdr, the enabled `clusterbase.sandbox` plugin opens a focused pane.

For Grok Build, run `ccp sbx open grok` and choose **Configure → Model**.
Enter a model ID listed by `grok models` after signing in to Grok Build, or
leave `default` to use your account’s default model. Choose **Done** to
return to setup.

Pass `codex`, `claude`, `opencode`, `grok`, `pi`, `amp`, `cluster` or `shell` to skip the picker. Use `ccp sbx open sessions` for saved sessions. Sign in inside the sandbox for Amp (`amp login`), Grok Build, OpenCode (`/connect`, `/models`) and Pi (`/login`, `/model`). The launcher leaves their local credentials on your machine. The launcher uses production. Check the workspace upload and login settings before starting. Use Resume for the existing checkout, Ctrl+] to detach, and Pause to preserve the guest while stopping compute charges. Paused storage remains billable.

Interactive shells opened by CCP or after exiting an agent use `/bin/bash` when available and fall back to `/bin/sh`. Use `ccp sbx exec` for explicit commands.

For a direct Unix shell without the picker, run `ccp sbx shell`. With no ID it creates a billable 15-minute development Sandbox. Exiting the shell leaves the Sandbox running until deletion or expiry. Pass an existing ID to reconnect without creating another Sandbox.

`ccp sbx create` defaults to development. Use `--template development` (also `default`), `--template desktop`, or `--template coding-agents` for a built-in image. For Codex or Claude Code, choose `coding-agents`, then run `ccp sbx shell "$SANDBOX_ID"` and sign in inside the guest. Older custom images may support plain exec without supporting interactive terminals.

Use `ccp sandbox create --root-disk-gib N` to request a capacity supported by the selected template or published environment. The size applies at creation.

If creation prints `Sandbox creation pending`, save the Sandbox ID and check
its status before continuing. A timeout can leave a Sandbox running. Check
your existing Sandboxes before submitting another request.

Check a known ID with `ccp sandbox get "$SANDBOX_ID" --json`, even if it no longer appears in the organization list. A deleted Sandbox cannot be resumed.
List Sandboxes with `ccp sandbox list --org-id "$CCP_ORG_ID" --json`.
Check `vm_status` for a paused VM even when the Sandbox lifecycle `status` is `running`. Older CCP versions may omit `vm_status`. Text output shows `paused` when the VM is suspended. Resumed Herdr panes use the saved repository or workspace name.
Delete one in automation with `ccp sandbox delete "$SANDBOX_ID" --yes`.
Wait for `deleted` if you need confirmation. While the status is `destroying`,
capacity may still be in use.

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
the Sandbox and its local work.

Apply a versioned, organization-scoped reusable Sandbox template:

```sh
ccp apply --file sandbox.yaml --org-id "$CCP_ORG_ID"
```

Reapplying an unchanged manifest reuses the template and its ready or
in-progress build. Use `--dry-run` to preview changes without saving them.
Add `--wait` to watch the build until it is ready (up to 30 minutes). Progress goes to stderr; `--json` returns the apply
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
of `debian`, `alpine`, `development`, `browser`, or `desktop`. Debian supports
only `apt` and Alpine supports only `apk`. The managed-agent bases (`development`, `browser`, `desktop`) keep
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

Use the `desktop` system template for a graphical desktop without a custom build.

Once a desktop Sandbox exists, open its read-only noVNC view without copying a
bearer into a browser URL:

```sh
ccp sandbox desktop sbx_... --ttl 20m
```

The command opens a token-free `127.0.0.1` URL and remains in the foreground.
The guest VNC server enforces view-only access; browser settings cannot enable
pointer, keyboard, or clipboard input on this transport.
The local viewer closes on Ctrl-C or when access expires.
Use `ccp sandbox connect` for non-browser automation that can set an
`Authorization` header itself.

For keyboard and pointer input, follow the [desktop control instructions](https://docs.clusterbase.ai/docs/platform/sandbox-desktop#take-input-control).
Keep the control token private and release the lease when finished.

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
build changes before launch.
Environment and workspace launch options follow the validated system base used
by the custom build; minimal Debian and Alpine bases do not support workspace
attachment.

If creation fails with `node_capacity_exhausted` or `sandbox_provisioning_busy`
and no Sandbox ID, wait before trying again.

## Published execution environment revisions

Set `ENVIRONMENT_REVISION_ID` to the published revision you want to launch.

```sh
ccp sandbox create --environment-revision "$ENVIRONMENT_REVISION_ID" --ttl 1h --org-id "$CCP_ORG_ID"
```

Do not combine `--environment-revision` with `--template`. Template edits do not
change a published revision. Archiving a revision leaves existing Sandboxes
intact. Creating a Sandbox does not run setup scripts, start Build chat or run CI.

## Read-only workspace files over HTTP

Use your access token to browse a running Sandbox.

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

## Managed Build workspaces

If `ccp` reports `runtime_environment_unavailable`, wait for credentials to
become available and retry. Do not copy a personal token into the Sandbox.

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

The GitHub origin and existing branch upstream remain unchanged. If Forge
reports `runtime_environment_unavailable`, ask the creator to check enrollment.

## Custom builds and system base updates

Rebuild a custom template to pick up changes to the base operating system.

## GitHub in development and desktop workspaces

User-owned development Sandboxes launched with workspace inputs (repositories,
environment variables, or Storage resources) use the creator's linked GitHub
identity for guest Git and `gh`. User-owned desktop Sandboxes receive the same
credential when their launch includes a GitHub HTTPS checkout, so `git fetch`
and `gh pr view` work from that checkout. Link GitHub before launch.
Do not paste a token into chat or ordinary environment variables.

## Workspace synchronization

The Console shows workspace progress on the Sandbox list and detail pages. The
`workspace_sync` field reports counts and bytes verified. On a capacity failure
inspect `required_bytes`, `available_bytes`, `required_inodes`, and `available_inodes`.
Start execution after Sandbox status is `running` and workspace phase is `ready`.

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


## Git operations on an existing direct VM

Use the owning user's bearer token with `POST /api/v1/vms/{vm_id}/git/clone`,
`git/init`, `git/commit-push`, or `git/init-commit-push`. These operations resume
paused VMs.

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

## GitHub repository links on a direct VM

`POST /api/v1/vms/{vm_id}/github/create` takes `repo_name`, optional `private`
and `description`. It creates a `cluster-build-` repository and links its metadata
to the VM; it does not initialize or push a guest checkout. Retrying the same
creation reuses the provider result and link. Changed privacy or description
for the saved intent returns a conflict.

List links with `GET /api/v1/vms/{vm_id}/github/repos`. Delete one link with
`DELETE /api/v1/vms/{vm_id}/github/repos/{repo_id}`, or all links with
`DELETE /api/v1/vms/{vm_id}/github`. Unlinking removes metadata only: the remote
repository and guest files remain.

## SSH keys and signed-URL uploads on a direct VM

`POST /api/v1/vms/{vm_id}/ssh/keys` takes `public_key` in OpenSSH public-key
format. Surrounding whitespace is accepted; malformed or multiline keys are
rejected before resume. The operation resumes a paused VM and installs the key
without duplicating an identical key.

`POST /api/v1/vms/{vm_id}/upload-files` takes `files`, an array of one to twenty
objects containing `url` and `filename`. Use HTTPS URLs. The guest downloads each
file into `/workspace/uploads` with a sanitized filename. Inspect `uploaded` and the
optional `failed` list: one failed download does not undo successful files.
Cancellation does not undo a key or file already installed.
