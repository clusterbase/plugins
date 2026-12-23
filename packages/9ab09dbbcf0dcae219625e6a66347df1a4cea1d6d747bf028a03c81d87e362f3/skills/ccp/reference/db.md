## Create a database

Run `ccp db create` in a terminal, select **Postgres** or **SQLite** with the
arrow keys, and press Enter. Postgres is highlighted by default. For scripts, pass `--type postgres` or
`--type sqlite`. Noninteractive creation defaults to Postgres.

List organization databases with `ccp db ls`. The TYPE column and the JSON
`type` field identify Postgres and SQLite. SQLite rows show the stable ID,
provisioning state, and bound App. Detached reservations still count toward
the owning organization’s limit.

### SQLite for a Serverless App

On an environment with SQLite enrollment enabled, run `ccp db create --type sqlite`
in a linked App directory or pass `--app-id <app-id>`. The command prints the
database ID. Repeating it for the same App returns the existing ID. It uses
the current caller’s App permissions. Provision the tables your App needs
before promoting its deployment.
Each SQLite database is capped at 64 MB. An organization can reserve eight
databases, including databases retained after App deletion or Project transfer.
At the organization limit a new bind returns HTTP 429. Binding an already
attached App returns its existing ID even at or above the limit. When every
ready SQLite pod is full, the API returns HTTP 503 and CCP reports that the
service is full. Retry after more capacity is available.
Allow a few seconds for a warm deployment to receive its binding. In the
server handler, use `await env.DB.query("SELECT title FROM todos WHERE id=?", [id])`.
The result is an array of row objects. For an atomic transaction, call
`env.DB.batch([{sql, params}, ...])` and read one result array per statement.
Use string, number or null parameters. The runtime selects the database and
authenticates each call.

### Managed Postgres

Use `ccp db create --type postgres --root-disk-gib 3` to request the staging 3 GiB candidate. Omit the flag to provision the default 5 GiB root.

```sh
ccp db create --type postgres [--name mydb] [--app-id A] [--org-id ORG] [--network backend]
ccp db ls [--org-id ORG] [--json]
ccp db get [DB_ID]
ccp db delete <DB_ID>
```

`ccp db create --type postgres` writes `database_id`, `database_token`, and `organization_id` to
`.ccp/config.json` and binds the selected App when possible. A networked bound
App must already select the same existing network through `[network]` and
`ccp deploy`; a mismatch rejects creation before guest provisioning. It receives
a native PostgreSQL `DATABASE_URL`; the existing HTTPS interface
uses `DATABASE_HTTP_URL` and `DATABASE_HTTP_TOKEN`. The CLI mirrors only the
HTTP values into local `.env` so code-only deploys preserve the server-managed
native URL. Binding manages credentials only. Unbinding removes managed
environment keys and preserves the App network attachment; detaching the App
network revokes private connectivity. A correctly attached App can also use
valid credentials for an unbound database in that network.

Creation uses native database RPC and returns credentials after the database proxy, requested private network
and linked App are ready. An organization API key requires `compute:use`;
its verified organization and billing account determine the payer.
Creation allows up to 250 seconds; database reads retain a 10-second server
budget. A caller's shorter RPC deadline still applies. If creation is canceled,
check `ccp db ls` before retrying: committed provisioning intent may still exist
until the database owner finishes recovery.
If creation reports `provision_pending`, cleanup is still being reconciled.
Wait for cleanup before retrying creation with the same name.

The API's `POST /api/v1/databases/{id}/reprovision` rebuilds a database whose
backing VM is gone. It preserves its existing HTTP/native credentials and linked
App environment, returns the stable host and latest completed backup ID, and
does not restore data. Restore a completed backup separately after rebuilding.
A surviving or unreadable backing VM, missing token hash, or an active lifecycle
operation rejects the rebuild before provisioning.

`--network` joins the database to the named organization-scoped private network.
The database name becomes `<name>.<network>.internal`, so both names must be
lowercase DNS labels. Networked databases and compute members can connect
across VM nodes.

For a ready, running database created without a network:

```bash
ccp db attach-network backend --db-id db-ID
```

This calls `POST /api/v1/databases/{id}/network` with `{"network":"backend"}`.
It retains the existing guest, data, HTTP token and managed native credential.
A database without a managed native credential keeps native login disabled;
use `POST /api/v1/databases/{id}/native-access/enable` separately when needed.
For a bound App, select the same organization network before enabling native
access so the App owner can publish its managed `DATABASE_URL`.
Attachment briefly restarts db-proxy. Success requires current private-network
acknowledgements. If the request is interrupted or returns
`network_attachment_pending`, retry the same command; the owner also reconciles
saved intent. Selecting a different network is rejected. Wake paused databases
before attaching. This command does not create or rotate credentials.


`ccp db ls` lists managed Postgres databases across the organization, sorts the project-linked database first,
and marks it `linked`. `--json` preserves all rows and public database fields,
including `project_id`, client mode, network name, and credential generation.
Human list/info output shows effective `availability`, not provisioning completion.
JSON retains `status` (the provisioning lifecycle), nullable `runtime_status` and
`pause_reason`, plus `availability`, `postgres_status`, and `postgres_checked_at`.
`billing_paused` means the guest is paused for Billing; `checking` means a running
guest has no fresh SQL readiness observation. Only `available` has a successful
SQL probe from the current running guest generation within the last 90 seconds.
The probe reaches db-proxy's local `SELECT 1`; it does not attest application
credentials or cross-node connectivity. Read/status requests never wake guests.

`pause_reason=billing_unavailable` identifies a prolonged Billing policy outage,
not an insufficient-credit decision; availability remains `paused`. Existing
sessions may continue for at most 24 hours without a fresh Billing observation,
capped by their last known grace deadline. Restarting the API does not reset the
limit. The metering worker initiates safe suspension at the next reconciliation;
node failures can delay completion. Mail delivery failures do not extend grace.

Managed databases have no idle timeout. When billing enforcement or outage
expiry pauses a database, its owner retries current Billing admission without
waiting for public HTTP traffic.
Retries run on a 60-second worker cadence, backing off through 60, 120, 240 and
300 seconds; persisted retries survive API restart. After eligibility returns,
allow up to six minutes for the next attempt on an uncongested worker, then up
to three minutes for snapshot resume and one further cycle for SQL readiness.
Busy fleets additionally incur the bounded worker queue (100 records per batch,
four concurrent attempts, 240-second attempt budget). Continued denial leaves
the guest paused. An explicit user pause is preserved. Do not call public health
as a keepalive or edit VM state to force recovery. If recovery stalls, inspect
`pause_reason`, readiness age, the `managed_database_funding_retries` receipt and
`Managed database funded recovery remains pending` logs. A guest-resumed log
alone is not PostgreSQL readiness.

List, detail, and restore status observations use authenticated native database RPC;
missing or malformed records and unknown states fail the command. A fresh token
with organization memberships is required; an inaccessible detail is reported as
not found.
API clients can attach a database to a Project with
`PATCH /api/v1/databases/{id}` and `{"project_id":"PROJECT_ID"}`, or detach it
with `{"project_id":null}`. The field is required. Use a fresh member token;
the destination Project must belong to the database's current organization.
An active Project transfer rejects the change with `project_transfer_in_progress`;
retry after the transfer finishes. Attachment changes preserve the database's
VM, credentials, creator and lifecycle state.

`ccp db get` defaults to the same config or `.env` database identity used by SQL
commands; outside a linked project, pass an explicit ID.

Databases are organization-owned. Create and list resolve the organization in
this order: `--org-id`, the App project organization, the compute link organization,
the named context, `CCP_ORG_ID`, saved default, sole organization, or the interactive picker.
In headless multi-organization environments, use a saved default, pass
`--org-id`, or set `CCP_ORG_ID`.

`ccp db delete` requires `--yes` in headless mode and removes matching DB env from
local `.env` when the current project is linked to that Postgres database.
An organization owner can use the same command with a detached SQLite ID.
Deletion removes the live namespace and frees its reservation after the engine
confirms removal. A database still bound to an App returns `sqlite_database_bound`.
A pending release appears as `deleting` and still counts against the organization limit.

Local database hints use the guarded project-state reader. Malformed or retired
App identity fails before a database request; empty local database IDs and tokens are
missing credentials. Missing fields resolve individually from `.env`
`DATABASE_HTTP_URL` and `DATABASE_HTTP_TOKEN`; a host must be a single database
label under the selected context or `CCP_DB_BASE_DOMAIN`. A foreign host fails
before any request. Native `DATABASE_URL` is not an HTTP credential source.
Explicit database IDs (and paired SQL credentials) bypass
local state. App identity lookup needs no build entry point. Invalid project
state also prevents database deletion from clearing local environment values.

### SQL and migrations

```sh
ccp db exec '<SQL>' [--db-id D] [--token T]
ccp db migrate [--dir ./migrations] [--db-id D] [--token T]
ccp db migrate --status
```

Never use `ccp db connect` in headless mode. It opens a TUI and errors fast for
agents; use `ccp db exec` instead.

`ccp db exec` reaches the database over `https://<DB_ID>.<base-domain>`, where the
base domain is derived from `CCP_API_URL` (`api.example.dev` → `example.dev`), so it
follows whichever cluster the CLI is pointed at. If `CCP_API_URL` has no `api.`
prefix, `ccp db exec` fails asking for `CCP_DB_BASE_DOMAIN` rather than guessing —
set that variable to the cluster's base domain. Prefer `DATABASE_HTTP_URL` (the
bare proxy host injected on create) over rebuilding the host yourself in handler
code. Serverless Apps using Postgres.js or Drizzle use the native `DATABASE_URL`.

### Backups

```sh
ccp db backup create [--db-id D]
ccp db backup ls [--db-id D]
ccp db backup restore <BACKUP_ID> [--db-id D]
ccp db backup delete <BACKUP_ID> [--db-id D]
```

Restore and delete are destructive and require `--yes` in headless mode.

Backup creation and restore wait for completion. Failed or unexpected outcomes
exit nonzero and report errors on stderr; successful completion is printed on stdout.

All backup commands use authenticated native database RPCs and current database
organization access. Creation returns one backup ID before background transfer;
a competing backup is rejected. Restore tracks its accepted generation and archive,
so a later restore cannot be mistaken for completion of the original request.
Unknown states or malformed acknowledgements fail rather than report success.

Ready databases with a backing VM receive a scheduled backup when no completed
backup exists from the last day and no attempt was made in the last hour.
Retention keeps the seven newest completed backups and any older archive still
needed by restore recovery. Running backups and archives retained by an active or
failed restore cannot be deleted. Failed backup history remains available;
object cleanup failures keep the exact receipt for retry.

### Client access

```sh
ccp db client-access enable [DB_ID]
ccp db client-access disable [DB_ID]
```

CCP sends toggles through the native database RPC. The DB must be running.
For a Billing pause, restore eligibility and wait for owner recovery before retrying.
Explicit user pauses require an authorized resume. The
toggle restarts db-proxy, so in-flight requests can fail and clients should
retry.

The toggle is idempotent. The API first commits the desired mode, then reconciles
db-proxy and records the applied generation. If convergence cannot finish in the
request, CCP reports that client-access configuration is being reconciled
(the HTTP contract is `client_access_pending`, 503). Retry safely; background
recovery also resumes the same operation. Do not destroy and recreate the
database to recover a pending toggle. If it remains pending, inspect VM and
db-proxy health without discarding database state.

Do not use `ccp compute restart` for managed DBs. They are not compute services.
