## Inspect CI locally

`ccp ci plan [DIRECTORY] [--file FILE] [--json]` reads the same local YAML as
`ccp ci` without Git, login, command execution or submission. Put `plan` before
the directory and flags. Use `./plan` to submit a directory named plan.

Use the job order, `needs`, service names, environment pins, step counts and
artifact mappings to review the graph. A single job is labeled `job`. The plan
omits shell commands and environment variables. The server validates the full
spec at submission. A local plan cannot predict cache hits, changed paths,
access or capacity.

## Check admission with CI

Use `ccp ci plan --server --org-id ORG --file FILE --json` with a Git origin,
a commit and organization credentials. On detached HEAD pass `--git-ref REF`.
The server sees the same spec and source metadata as submission. Keep secrets
out of the spec. No guest starts and no request ID is claimed.

Read `queue.fits` on a fresh preview. A full queue still returns a successful
inspection. Cache support does not predict a hit. Billing, environment
availability and dispatch are checked later. Use `--request-id ID` to inspect
a prior submission by the same actor in the same organization. Job and workflow
IDs are checked separately. Within that scope, identical inputs return a replay
with the existing ID and changed inputs cause a conflict. To start work, submit separately with `ccp ci`.

## Submit ephemeral build jobs

`ccp ci` submits `.cluster-ci.yaml` as one job or a workflow and exits with
the remote result. Each job has its own isolated machine.

```sh
ccp ci [DIRECTORY] [--file FILE] [--org-id O] [--git-ref REF] [--request-id ID] [--no-wait] [--json]
```

Defaults:

- directory: `.`
- file: `<directory>/.cluster-ci.yaml` or `.cluster-ci.yml`
- git ref: current branch

The directory must be a git repo with an `origin` remote. The CLI sends the spec
as normalized JSON together with the current full commit SHA. The server clones
public repositories or authorized GitHub repositories and checks out that
exact commit; the branch is display metadata only. If local `HEAD` differs from
the remote branch, the CLI warns before submission.

Each invocation generates a fresh request ID and prints it to stderr before
submission. If the response is lost, repeat the same command with
`--request-id ID`, preserving the repository, commit, ref and specification.
For the same submission kind, actor and organization, CI returns the original job or workflow, including
its current terminal result. A fresh execution requires a new request ID.
IDs contain 1–128 ASCII letters, digits, `.`, `:`, `_` or `-`.

Reusing an ID with changed inputs returns a conflict. JSON object key order is
irrelevant; explicitly adding defaults or changing a command is a different input.
Accepted requests keep their original image and timeout when retried, even after
the environment is archived or the queue fills. Current organization membership
is still required. Native and HTTP callers must supply `request_id`.
Workflow request IDs beginning with `github-graph:` or `cache-seed:` are reserved for internal requests.

Submission pins the selected published environment image (or the default
build-machine image), resources, billing identity and
effective timeout. Server timeout defaults and limits apply when the job is
accepted; later configuration changes do not change queued jobs. A job with an
invalid or missing launch receipt fails before provisioning and must be
resubmitted with a new request ID.

When no node has capacity, the job remains `scheduling` and its setup logs show
“Waiting for node capacity”. It retries every five seconds within the five-minute
setup budget, which also covers provisioning and checkout. Cancellation remains
available while waiting. Exhausting that budget fails the job with `setup_timeout`;
the command timeout starts only after checkout succeeds. Billing failures and
ambiguous VM creation failures are not retried as capacity shortages.

Job results contain result metadata, not the submitted environment or raw spec.
Native log following resumes after an exact cursor and ends with the terminal
marker. Artifact and archived-log downloads require current organization access
and use the immutable winning object generation.

Minimal spec shape:

```yaml
version: 1
timeout_sec: 600

steps:
  - name: Test CLI
    run: cargo test -p ccp
```

Step `name` is an optional display label (1–120 characters after trimming; no
control characters). Unnamed commands appear as “Step 1”, “Step 2”, and so on.
The CI gRPC job includes durable ordered step states, start/end times and command
exit codes. Streamed log entries carry their step ID. Portal groups this output
into collapsible steps; completed runs retain step metadata after live logs expire.
Old runs without step records show ungrouped output. Optional cache/artifact/log
publication steps can fail while the job's commands still pass.

`--json` prints one machine-readable result line and suppresses streamed logs.
`--no-wait` submits and prints the job ID without waiting.

Use a saved default, `--org-id`, or `CCP_ORG_ID` for multi-org accounts. The command exits with
the build exit code when waiting, so it can gate scripts directly.

A failed build forwards its nonzero exit code only when it is between `1` and `255` inclusive;
missing, zero, or out-of-range codes become `1`. Timeout and cancellation use
`124` and `130`. The JSON `exit_code` matches the command exit status.

### Multi-job workflows

Use `max_parallel` and a list of one to eight jobs at the YAML root. Put each
versioned job definition under `spec`. CCP supplies identity and the source
commit for every job. For example, save this as `.cluster-ci.yaml` and run
`ccp ci` from the repository root.

```yaml
max_parallel: 2
jobs:
  - name: compile
    spec:
      version: 1
      steps: [{run: make package}]
      artifacts: [{name: bundle, path: dist/package.tar}]
  - name: test
    needs: [compile]
    inputs:
      package.tar: {job: compile, artifact: bundle}
    spec:
      version: 1
      steps: [{run: make test PACKAGE=/ci-inputs/package.tar}]
```

Jobs run after every direct dependency passes. Only declared outputs from
direct dependencies can be mounted under `/ci-inputs`. Failures cancel
descendants. Independent jobs continue. Set `max_parallel` from 1 to 8.

CCP labels logs by job. `--no-wait` prints the workflow ID and named child IDs.
`--json` returns one object with `id` and `jobs`, plus `status` and `exit_code`
when waiting. A failed job takes precedence over a timeout or cancellation.
When several fail, the first by job name supplies the exit code. To resume
waiting, repeat the submission with the original `--request-id`.

GitHub accepts the same YAML for enrolled workflows. One check links each job
and fails if a declared artifact is missing. The trusted base supplies the
workflow for pull requests.

### Job environments

To reuse a published cloud Build environment, add its immutable revision ID:

```yaml
version: 1
environment_revision_id: envr_REPLACE_WITH_PUBLISHED_REVISION
timeout_sec: 600
steps:
  - run: make check
  - run: make build
artifacts:
  - name: server
    path: dist/server
  - name: SHA256SUMS
    path: dist/SHA256SUMS
```

Use the revision ID returned by `EnvironmentRevisionsService`, not an Agents saved
environment ID or template name. The revision must belong to the selected
organization and remain available at submission. Publication freezes dependencies
in the image and startup configuration; editing a recipe requires a new publication.
An accepted job retains its exact image even if the revision is later archived.

Each job gets a fresh VM. CI checks out its exact commit at `/workspace/repository`,
withdraws checkout credentials, and runs the published startup script before the
steps. Set the startup working directory to `/workspace/repository` when it needs
that checkout. Startup failure or timeout prevents steps from running. Logs,
cancellation, timeouts and VM cleanup use the normal CI lifecycle. Commands are
explicit: CI does not infer which test runner or build command your service uses.

Use `services: [postgres, redis, clickhouse]` to start authenticated loopback
databases. List only the services you need. Pin a published revision with the
corresponding server and client tools installed and automatic startup disabled.
For ClickHouse, include the `clickhouse` binary on PATH and a dedicated
`clickhouse` user and group. After readiness checks, CI supplies the variables
for each requested service.

- PostgreSQL supplies `DATABASE_URL`.
- Redis supplies `REDIS_URL` with databases 0–1023 available.
- ClickHouse supplies `CLICKHOUSE_URL` for HTTP and `CLICKHOUSE_PASSWORD` for
  the `default` user. Load SQL with `clickhouse client --host 127.0.0.1 --multiquery < schema.sql`.

Leave those variables to CI. Keep credentials out of logs and artifacts.
The databases and their data disappear with the guest.

For a private browser, add `{crawlerd: stb_REPLACE_WITH_BUILD_ID}` to the
services list. Pin a `crawlerd-lightpanda` build with one private WebSocket
port named `cdp`. The job needs Python 3, trusted TLS roots and a timeout
of 60–3600 seconds. CI supplies `CDP_URL` and `CDP_BEARER_TOKEN` after probing
the separately billed Sandbox and releases it when the job ends.

Secondary repositories use exact commits and distinct sibling directories:

```yaml
sources:
  - repository: https://github.com/example/rig.git
    commit: 0123456789abcdef0123456789abcdef01234567
    path: rig
```

CI clones this source at `/workspace/rig` before any user command. Paths must be
single directory names; the main `repository` directory and platform directories
are reserved. At most ten secondary sources are accepted.

Private dependency fetching is an explicit phase before environment startup:

```yaml
dependencies:
  github_repositories:
    - example/protocol
  steps:
    - run: cargo fetch --locked
```

Every declared repository requires current linked-account access to the same
GitHub App installation. The dependency phase receives an installation token
restricted to those repositories with `contents:read`, through the existing Git
HTTPS credential helper. It does not receive the personal checkout token. SSH
Cargo URLs need a process-local HTTPS rewrite during fetching. Dependency output
is masked and retained; failure prevents startup and checks. Credential withdrawal
must be acknowledged before startup or checks run. GitHub grants are short-lived;
withdrawal removes guest delivery, not copies deliberately made by dependency
commands. Only run dependency preparation that you trust with the declared read
access. No token is persisted in the CI specification or reusable image.

The sequence is checkout → dependency preparation → environment startup → caches
→ steps → output capture → cleanup. For Cargo, run `cargo fetch --locked` in
preparation and set `CARGO_NET_OFFLINE=true` for checks to prove that preparation
was complete. Dependency commands can explicitly override that variable while
fetching. A cache is an optional accelerator, not a dependency source.

For an enrolled GitHub PR image build, opt in to the repository's Rust compiler cache:

```yaml
cache:
  - ecosystem: sccache
```

Pushing another commit to an open PR cancels queued and running checks for
the superseded head. A check shared by another open enrolled PR continues.
Pushing the original commit again creates a fresh check after supersession.

On staging, maintainers can apply the `ci:8-vcpu` GitHub label to an Agents PR
before pushing the commit to benchmark. The Linux image check then gets eight
vCPUs and 8192 MiB on the same build-machine image. The checks job and trusted
cache seed keep their own standard worker sizes. Admission fixes the size for
that run, so changing a label takes effect on a new commit.

Infra observes the trusted base workflow and schedules one seed build per base commit
and workflow. It runs that exact base source with permission to create cache objects.
PR jobs receive read access scoped to the organization, repository and workflow
definition. Manual submissions and bootstrap workflows build cold. On a cache miss,
the compiler builds from source. Keep release artifacts independent of cache availability.

Infra delivers the job's short-lived GCS grant at `/run/cluster-ci/sccache.json`
after dependency credentials are withdrawn. For a Dockerfile, forward this file only
with a BuildKit secret mount. Its `bucket`, `prefix` and `mode` configure sccache;
its `accessToken` is for sccache's GCS credentials endpoint inside the compile step.
Keep the grant out of build contexts, layers, logs and artifacts. The job logs and
sccache statistics distinguish an enabled grant from actual compiler cache hits.

Artifacts declare up to ten uniquely named files. Names use 1–120 ASCII letters,
digits, `.`, `_` or `-` and cannot be `.` or `..`. Paths are repository-relative;
absolute paths and parent traversal are rejected. Each file must be nonempty and
at most 256 MiB. Each upload has its own step and immutable receipt. A missing or
failed optional upload does not hide other successful outputs or change the check
result. Failed, cancelled and timed-out jobs do not publish artifact winners.

`--json` exposes an `artifacts` list containing each `name`, `source_url`,
`size_bytes` and `sha256`. Portal displays those files with independent downloads.
Native callers select `ArtifactDownloadRequest.artifact_name` from that list;
downloads recheck current organization access and pin the retained generation.
The old singular `artifact` specification is rejected. These are run outputs,
not releases; release publication remains a separate operation.
