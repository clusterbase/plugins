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

Creation returns credentials when the database, requested network and linked
App are ready. Organization API keys require `compute:use`. If creation is
interrupted, check `ccp db ls` before retrying. If you see `provision_pending`,
cleanup is still in progress.
Wait for cleanup before retrying creation with the same name.

The API's `POST /api/v1/databases/{id}/reprovision` rebuilds a database whose
backing VM is gone. It preserves its existing HTTP/native credentials and linked
App environment, returns the stable host and latest completed backup ID, and
does not restore data. Restore a completed backup separately after rebuilding.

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
Attachment can briefly interrupt connections. If the request is interrupted
or returns `network_attachment_pending`, retry with the same network. Wake
paused databases before attaching. Attachment does not rotate credentials.

`ccp db ls` lists managed Postgres databases across the organization, sorts the project-linked database first,
and marks it `linked`. `--json` preserves all rows and public database fields,
including `project_id`, client mode, network name, and credential generation.
Human list/info output shows effective `availability`, not provisioning completion.
JSON retains `status` (the provisioning lifecycle), nullable `runtime_status` and
`pause_reason`, plus `availability`, `postgres_status`, and `postgres_checked_at`.
`billing_paused` indicates a billing pause. `checking` means SQL readiness is
unconfirmed. Wait for `available` before connecting. Checking status does not
wake a paused database.

For a billing pause, resolve any payment issue and check availability again. `pause_reason=billing_unavailable`
indicates a billing service outage.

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
`CCP_ORG_ID`, saved default, sole organization, or the interactive picker.
In headless multi-organization environments, use a saved default, pass
`--org-id`, or set `CCP_ORG_ID`.

`ccp db delete` requires `--yes` in headless mode and removes matching DB env from
local `.env` when the current project is linked to that Postgres database.
An organization owner can use the same command with a detached SQLite ID.
Deletion removes the live namespace and frees its reservation after the engine
confirms removal. A database still bound to an App returns `sqlite_database_bound`.
A pending release appears as `deleting` and still counts against the organization limit.

When local database credentials are incomplete, ccp checks `DATABASE_HTTP_URL`
and `DATABASE_HTTP_TOKEN` in `.env`. The native `DATABASE_URL` cannot supply
HTTP credentials.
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

Use the supplied `DATABASE_HTTP_URL` for HTTP queries. Serverless Apps
using Postgres.js or Drizzle use the native `DATABASE_URL`.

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

Backup commands require organization access. Save the backup ID returned
when the transfer starts. Only one backup can run at a time.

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

The database must be running. Changing client access can interrupt queries.
Retry any affected queries. If the toggle returns `client_access_pending`
(HTTP 503), wait and retry the same toggle. Keep the existing database.

Do not use `ccp compute restart` for managed DBs. They are not compute services.
