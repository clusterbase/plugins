## Apps: scaffold, deploy, logs, and local dev

Use this topic for serverless apps. Compute services use
`reference/compute.md`.

### Capsules Workers

For trusted Wrangler projects with `[app]` and `runtime = "capsules"` in `cluster.toml`, run
`ccp dev` in the directory containing both the TOML file and `wrangler.json` or `wrangler.jsonc`.
Put `cluster-capsules` and esbuild on PATH. The default is `127.0.0.1:8000`. Only `--hostname`
and `--port` are supported. Celld reads bindings, assets and entry points from Wrangler and
local values from `.dev.vars` or dotenv files. Keep `.celld/` out of version control.
Validate with `cluster-capsules deploy --dry-run`. In the enabled staging organization, an App writer runs
`ccp --context staging deploy --prod --app APP_ID`. The first deploy provisions or joins the trusted
Project’s shared pool. The pilot accepts one bundled JavaScript Worker with Durable Objects and has
no previews. Deployments are private by default. Set `public_https = true` under `[app]` in
`cluster.toml` to opt in before the first deploy. Keep this setting, the publisher and Wrangler
script name unchanged for subsequent deployments. Use user credentials. CCP prints the public URL
after 30 seconds of successful public revision checks. Private Apps return no URL. With `--json`,
read `deployment_id`, `published`, `revision` and `url` (null for private Apps).
A timeout can leave a deployment pending or already published. Retry the same bundle to reuse its ID.
Check every replica separately when qualifying a rollout. Skip the Serverless steps below.

### Scaffold, preview, and first deploy

```sh
ccp init my-app --template react   # blank | api | static | react
ccp init my-app --template react --no-tailwind   # React with plain CSS
cd my-app
ccp dev                           # open http://localhost:8000
# In another shell, after validation:
ccp build
ccp deploy                        # hosted preview; --prod publishes production
```

CCP prints the deployment ID and URL on acceptance, then waits for serving runtimes to activate the handler and required client assets. A successful JSON receipt includes `"status": "ready"`. A readiness timeout identifies the accepted deployment and exits nonzero.

Read this runbook before scaffolding or deploying. Inspect existing projects
first and preserve their established structure and tooling. Prefer
`ccp init <name> --template react` for suitable new React apps and
`ccp init <name> --template static` for simple HTML sites.

In Build, start `ccp dev` in the background, verify
`http://127.0.0.1:8000` from the workspace, then call `show_preview` with no
arguments. The Sandbox preview routes port 8000; it is separate from a hosted
CCP deployment. Run `ccp build` and relevant project checks before deployment.

The development preview updates automatically after a successful rebuild; do not
repeat `show_preview` just to reload the same URL. After editing, wait for the
watcher's new `[dev] ready` and verify `curl -fsS http://127.0.0.1:8000/_cluster/dev/status`
reports `status: ready` with a newer revision before saying the preview is ready.
The status endpoint contains only build state and revision, not source or logs.
A failed rebuild keeps the last working page and displays a failure notice: fix
the reported compiler error and wait for the next successful revision. Refreshing
the iframe cannot fix a failed build, and preview refresh does not deploy the App.

`ccp init`, Project creation, and App deployment use the same name cleanup:
lowercase, replace runs of non-ASCII-alphanumeric characters (including spaces,
underscores, and punctuation) with a hyphen, then trim edge hyphens. For example,
`ccp init "AI news"` creates `ai-news/` with package name `ai-news`.
The cleaned name must be 2–64 characters; unusable names are rejected without
fallback names or truncation. Init rejects paths and never overwrites an existing
target. The interactive name prompt allows corrections without restarting.

`ccp init` also creates a git repository with an initial commit of the
scaffold, unless the target directory is already inside one; `--no-git` skips
this. It is best-effort: a missing `git` or an unconfigured commit identity
prints a notice and never fails the scaffold.

An unlinked headless deploy resolves an org and creates a new Project and App.
Existing names cause a conflict; select the intended App explicitly with
`--app-id` or `ccp link` to deploy to an existing identity. Org resolution is `--org-id` > project
config > named context > `CCP_ORG_ID` > saved default > sole-org auto-pick > error. The Project, App, and org
IDs land in `.ccp/config.json` (gitignored local state — not committed).

Manage Projects directly when needed:

```sh
ccp project list [--org-id O]
ccp project create my-project [--org-id O]
ccp project delete my-project --yes [--org-id O]
```

App creation, listing, identity reads and deletion, environment synchronization,
and deployment creation, activation, promotion and removal use the native Infra
App RPC service on the selected context's API endpoint. A missing RPC indicates
a CLI/API version mismatch; align their releases instead of deleting local
Project state or retrying over HTTP.

Project names are normalized to lowercase kebab-case. Removing a Project also
deletes its Apps and Deployments through the App owner. Databases, Compute and
Stores remain available with their Project association cleared. If deletion
reports pending cleanup or a concurrent Project change, retry the same command;
the Project remains until App cleanup finishes. Withdraw externally owned
Domain bindings before retrying a Domain-withdrawal rejection.

To target the same App from CI or another machine, pass `--app-id` and
set `CCP_ORG_ID` (dev VMs get `CCP_ORG_ID` + `CCP_SESSION_TOKEN` auto-injected)
rather than committing `.ccp/config.json`.

### Private backend networks

Select an existing network in the App's organization using the shared root table:

```toml
[network]
name = "backend"
```

The network must already exist through a Compute or managed-database member.
`ccp deploy` applies this selection to the App for production and preview
Deployments. Removing `[network]` explicitly detaches on the next deploy.
The API's partial-update contract differs: omitted `network` preserves selection,
a name selects, and `null` detaches. `skip_redeploy` does not defer attachment
changes. `ccp ls` inside a linked App shows the network and convergence state;
`ccp ls --json` includes immutable ID, desired/published generations and expiry.

Use Postgres.js or Drizzle with a valid PostgreSQL URL for a ready database in
that network on port 5432. Fetch an always-on Compute member using its declared
service port, for example `fetch("http://catalog.backend.internal:8080/items")`.
HTTP and HTTPS are supported on that exact port (1–65535); arbitrary extra ports,
TCP and UDP are not. HTTPS verifies the private backend's hostname and certificate
against the runtime trust store. Backend authentication remains the caller's
responsibility. A second eligible backend in the same network needs no App binding.

Parallel private fetches wait for one of four active HTTP stream slots per
isolate, within the existing 64-session fetch budget. The ten-second connection
deadline includes that wait. Finished or cancelled responses release capacity;
idle HTTP connections do not reserve slots. Consume or cancel response bodies
promptly so later requests can proceed.

Environment variables alone cannot grant network access. Binding a database
supplies managed credentials; attachment grants network connectivity. Private
names never fall back to public DNS or public backend routing. Every redirect is
authorized again, and cross-origin redirects strip Authorization and Cookie.
For a browser-facing proxy, use `redirect: "manual"` to return the backend's
redirect status, Location and cookies to the browser. `redirect: "error"` rejects
redirect responses without contacting the next destination.
Fetch streams request and response bodies, supports AbortSignal cancellation, and
has a 30-second total deadline. A streaming request body cannot be replayed by a
307/308 redirect. Public fetch retains its private-address SSRF restrictions.

A missing or foreign network fails selection. A deleted and recreated network
with the same name requires explicit detach followed by selection of the new
identity. Ownership transfer detaches. `pending` means publication is incomplete;
`unavailable` means fresh authority is absent. Renewal runs every 20 seconds,
with runtime refresh every five seconds and at most 60 seconds of authority.
Restart requires a fresh publication. Detach or authority expiry also closes warm
connections; clients may reconnect after fresh authority returns.

### A config written before the App rename

A `.ccp/config.json` that links the project by `function_id` (the pre-rename
key) is **rejected**, not silently ignored:

```
.ccp/config.json predates the App rename: it links this project by
`function_id`, which is no longer read.
```

Relink explicitly — the id itself did not change, only the key name:

```sh
ccp deploy --app-id <the id from the error>
```

That clears the retired key and links the project properly; every later command
works normally. Do not delete the key by hand: names cannot identify the original App safely.

### Deploy

```sh
ccp deploy [--prod] [--no-minify] [--org-id O] [--app-id A] [--public-dir DIR] [PATH]
```

- Linked config or explicit `--org-id` plus `--app-id` deploys to that
  App without prompting.
- Unlinked headless deploy creates a new Project and App. An existing App or
  Project name is not permission to reuse it; resolve explicit linkage instead.
- Preview deploy is the default; `--prod` promotes the new deployment to prod.
- The deployment URL is printed on stdout.

Before deploying, resolve the intended project, App, and organization from
existing linkage and explicit user intent. Inspect with `ccp list` and link
explicitly with `ccp link --org-id O --app-id A` when needed. An exact same-name
match in an unlinked directory does not establish that it is the intended App;
resolve ambiguity before deploying. Never delete linkage to bypass an error or
silently deploy to a replacement App.

After deploying, request the returned URL and verify the app before reporting
success. If the command times out or its result is uncertain, inspect
`ccp list` for the attempted deployment before retrying. Do not create a second
deployment merely because the first response was lost.

`ccp deploy` merges local `.env` into remote env. Keys present locally are
added/updated; absent keys are preserved server-side. A failed env write aborts
the deploy.

Asset uploads run at most two at a time. Deployment activation requires every
code and asset upload to succeed; an upload error leaves the previous deployment
active. Concurrent deployments can still encounter Storage admission limits.

Plain Apps bundle with the native `esbuild` executable; Node and a project-local
esbuild package are not required. Tailwind Apps use Node.js 22+ and CCP's shared,
locked compiler installation. `ccp init --template react` prepares it once;
after cloning or using `--no-install`, run `ccp setup` and your package manager's
locked install. Do not add esbuild, PostCSS, or the Tailwind PostCSS plugin to an
App just to satisfy CCP. Keep `tailwindcss` for the project's CSS imports.
In a Desktop Build session, run `ccp dev` directly. The managed toolchain supplies the compiler and local preview requires no CCP login.
Build/dev/deploy never download dependencies. `ccp doctor` reports host tools.
When piping `ccp doctor` to `head`, use `set -o pipefail` to retain the doctor exit status if a health check fails.

New React apps use Tailwind v4 by default. For a plain-CSS starter, use
`ccp init my-app --template react --no-tailwind`. The flag is valid only for React
and changes the generated styles, dependencies and guidance. Build/dev/deploy
infer styling from the project; they do not need a styling flag.
In the default starter, `src/styles.css` imports Tailwind and
owns `@theme` tokens; components use complete utility names in `className`.
`ccp dev` retains a compiler worker between edits, and build/deploy use the same
pipeline. No CDN compiler or separate Tailwind watcher is needed. Source detection
starts at the project root and includes SSR components. Use `@source` for extra
project source directories; keep declared source directories within the project.
Package/lockfile changes recreate the compiler session. Compilation failures keep
the last successful preview; fix and save to retry. Ordinary CSS/CSS modules remain
supported. Canvas currently uses plain CSS and does not run Tailwind processing.

### Bundle optimization

`ccp build` and `ccp deploy` minify server/client JavaScript and bundled CSS by
default, including preview deployments. Use `--no-minify` on either command
for readable output when debugging. Static files copied from the assets directory
are unchanged. `ccp dev` keeps bundles readable, including with `--prod` (which
selects production dependencies, not minification).

Source maps are not generated or uploaded. Use `--no-minify` for deployed bundle
debugging until source-map delivery is supported.

### Client bundle and CSS imports

When `cluster.toml`'s `[serverless]` sets `client` (e.g. `src/main.tsx`), that entry is
bundled for the browser and served at `/{stem}.js` (`main.js`). CSS imported
from the client (`import "./App.css"` — multiple files, `@import`, and
`*.module.css` all work) is bundled into a single `/{stem}.css` (`main.css`).

The server entry may import CSS too — that is how SSR shares a component with
the client. Stylesheets reached from the handler are discarded (the client is
the sole producer of `/{stem}.css`), so **import the same styles from the
client entry**, which SSR does naturally by sharing the component. Two notes:

- With **no** `"client"` entry there is nothing to serve the stylesheet, so a
  CSS import from the handler is still a deploy error.
- `*.module.css` from the handler is a warning, not an error: class names
  resolve correctly, but esbuild builds the two entries as separate graphs, so
  the generated names can disagree if two `*.module.css` files share a
  basename. Prefer plain CSS, or unique basenames, for shared components.

A root `index.html` (Vite convention) is inlined into `__pages` at build time:
`<script>` tags referencing the client source (`src="/src/main.tsx"`) are
rewritten to the built bundle, and a `<link rel="stylesheet">` for the emitted
CSS is injected before `</head>`. Hand-managed HTML that already references
built names passes through untouched.

### Public assets and `serveAsset`

Use `public/` or `--public-dir DIR` for verbatim static assets (favicons,
images, fonts) referenced by absolute URL. HTML files in it are inlined into
`__pages`; other assets are served same-origin from disk by the runtime, with
nested paths preserved. A `public/` file whose path collides with a bundler
output (`main.js`, `main.css`) fails the deploy instead of silently shadowing
it.

Inside a handler, `await serveAsset(path)` returns a `Response` for a deployed
public asset. Use it for auth-gated assets, SSR reads, and catch-all fallbacks.
Missing assets return a 404 `Response`; traversal or absolute paths reject.

### Logs

```sh
ccp logs [APP_ID] [-n LIMIT] [--level info,warn,error,debug] \
  [--deployment DEPLOYMENT_ID] [-f]
```

`APP_ID` falls back to `.ccp/config.json`. Output is one plain line per
entry and pipes cleanly.

App logs use native `ListAppLogs` and `StreamAppLogs` RPCs. A snapshot returns
the newest entries in chronological order; `-f` prints entries as they arrive
and ignores heartbeat records. Filters and session identity travel in the typed
request and bearer metadata. Live subscriptions do not inherit the unary request
deadline, and Ctrl-C closes the subscription. This dev CLI requires the matching
App RPC service; it does not fall back to HTTP log routes.

### Web analytics

```sh
ccp analytics [APP_ID] [--period 24h|7d|30d|90d] \
  [--by url|referrer|browser|os|device|country]
```

Product traffic view for a deployed App — cookieless pageviews
(visitors, visits, pageviews, bounce rate, average visit); `--by` prints a
top-10 breakdown ranked by visitors. Default period is `7d`; `APP_ID`
falls back to `.ccp/config.json`. Collection is on by default per app
(toggle with `PATCH /apps/:id {"analytics_enabled": false}` via the
API). For per-request debugging use `ccp logs`, not analytics.
"Analytics backend is unavailable" means the ClickHouse store is down or not
configured in this environment — it never blocks serving traffic.

CCP reads summaries and breakdowns through native `GetAppAnalyticsStats` and
`ListAppAnalyticsMetrics` RPCs with bearer authentication and a 20-second deadline.
A missing summary is an error; an empty breakdown means no matching data. Ship
this CLI with the coordinated Rust API release; there is no App analytics HTTP
fallback.

Two collection tiers, selected per deployment by `analytics` under
`[serverless]` in `cluster.toml`:

- `"server"` (default): pageviews derived from HTML responses at the edge.
  Zero setup; SPA soft-navigations are not visible.
- `"client"`: on deploy, ccp injects `<script defer src="/_cluster/a.js">`
  into the root `index.html` (hand-managed HTML without a `</head>` gets a
  warning — embed the snippet yourself), and the runtime serves the tracker +
  `POST /_cluster/send` same-origin. Captures SPA route changes, screen size
  and page titles; server-derived counting is suppressed for that deployment
  so nothing double-counts. Switching tiers takes effect on the next deploy.

### Local dev

```sh
ccp dev                           # open http://localhost:8000
ccp dev --port 3000 --hostname 127.0.0.1  # explicit overrides
ccp build [--no-minify] [PATH]
```

A successful `ccp build` prints its output directory. New projects write the server bundle to `.ccp/build/index.js` and assets to `.ccp/build/public/`. Each successful rebuild replaces the directory. A failed build preserves the previous output.

In terminals and headless execution, open the printed Local URL (default
`http://localhost:8000`). For a LAN browser, use the Network URL for its interface.
`0.0.0.0` listens on all IPv4 interfaces, including localhost; it needs no
second localhost listener. `--port` and `--hostname` override independently.
Use `--hostname 127.0.0.1` for localhost-only access. Build's development
preview requires `0.0.0.0:8000`, regardless of overrides used elsewhere.

Use `ccp dev` directly for Cluster projects. Do not substitute package-manager
dev scripts when the goal is to run the Cluster local runtime.

### Editing an existing team App in Build

A GitHub-backed Project supplies repository-scoped GitHub App credentials for
checkout, branch pushes, and pull requests. Team members do not need personal
GitHub access to that repository. Use the session branch with ordinary `git`
and `gh`; credentials renew through the workspace runtime. GitHub branch
protection and review rules still apply.

If delivery authorization fails, preserve local edits and commits. Do not
replace the Project source, rewrite remotes with credentials, or switch to a
personal token. Resuming work in the session rechecks Project access and restores
credentials without recloning its source.

### Recover an editable App

Run `ccp app clone APP_ID` from the parent directory where you want the project.
CCP creates a directory named after the App and links it to the same App, Project,
and organization. It prints the production deployment it restored, or the newest
ready preview when there is no production deployment. Use `ccp dev` in that
directory to run it and `ccp deploy` to publish edits. Git is optional.

Source capture honors project ignore files outside the configured public assets
directory. Files in that directory are deployment inputs even when Git ignores
them. Capture excludes machine-local CCP state, environment files, recognized
credential files, dependencies, and unrelated build output. The recovered
manifest omits the local `dev.env_file` setting. Supply local environment
values separately. Deployments made before source capture need
a new deploy from the original project before they can be cloned.

### Link, list, promote, delete

```sh
ccp link --org-id O --app-id A
ccp list                 # alias: ccp ls
ccp promote DEPLOYMENT_ID
ccp undeploy DEPLOYMENT_ID
ccp app delete               # alias: ccp rm
```

`link` validates organization access before selecting the App and records its
server-owned Project identity. Organization precedence is `--org-id`, local
project organization, named context, `CCP_ORG_ID`, then the saved default. Headless linking requires
`--app-id`; without an organization hint, a sole organization is selected
automatically. Linking still prepares local App files.

`ccp ls` shows full deployment IDs and URLs for the linked App or, without a link, for the
selected organization across Projects. Narrow terminals stack URLs and IDs
below each deployment. OSC 8 terminals can shorten long URL labels while
keeping the full link target. Use `ccp ls --json` for the full
`deployments` array and copy `id` for promotion or removal. Promote another
deployment before removing the current production deployment.
Use `ccp app ls --json` for the organization’s `apps` array, including undeployed Apps.

`promote` and `remove` read linked App identity without requiring build files or
initializing a project. Promotion still reads a custom OIDC callback from
`cluster.toml` for redirect registration. An unlinked directory fails with a `ccp link` instruction.

`undeploy` and `remove` require `--yes` in headless mode.
After connecting, `ccp remove` retries the same App ID for up to two minutes
when the service returns `ABORTED` or `UNAVAILABLE`, including during credential
withdrawal. A timeout preserves the local identity so you can retry.

### Moving a Project between organizations

Use the Portal's Project transfer action. The actor must own both organizations.
The Project moves with its Apps, deployments, Stores, databases and Compute;
resource IDs, addresses, data and credentials are preserved. Future usage is
billed to the destination and past usage remains with the source organization.
A linked GitHub or Forge repository stays linked when its identity is accessible.
After transfer, recover editable deployment source with `ccp app clone APP_ID`.

Review the preview's blockers before confirming. Busy resources, conflicting
names or Store quota, cross-Project database bindings, installed organization
credentials, and modern organization-owned domains require resolution first.
The transfer does not revoke existing database or application credentials.

For API clients, POST `/api/v1/serverless/projects/{project_id}/transfer/preview`
with `source_organization_id` and `destination_organization_id`, then POST
`/transfer` with the same fields plus a fresh UUID `id`. On a lost response or
`transfer_publication_pending`, retry the exact body and ID. Success returns the
original ownership receipt; there is no status polling or replacement-credential
endpoint. After transfer, update the local CCP organization selection to the
destination while retaining the existing Project and App IDs.

### Cluster Bot Computers

Fresh CCP-enabled Computers include the CLI, Node/npm, Bun, esbuild, Git, and
these runbooks. Use the Computer shell tools under `/workspace` (keep scratch work in
`/workspace/scratch`); do not install
or update managed tools or run `ccp auth login`. The managed wrapper selects the
Computer organization and reloads current credentials for each invocation,
including commands launched from a shell opened before token rotation.

Run `ccp dev` in the background, verify `http://127.0.0.1:8000` with shell tools,
and open that address in the visible desktop browser. Check the changed page
visually before reporting success. Build and run the project's checks without
deploying unless requested; production still requires explicit authorization.
Do not use Build-only preview or registration tools for this workflow.

Credentials and refresh authority are infrastructure-owned. Missing, expired,
or revoked authorization fails closed; never inspect token values or switch to
another organization to bypass a failure. A running local dev server may keep
serving during token expiry. Already-running API operations do not gain a new
token by changing environment files: inspect deployment state before retrying
an uncertain operation, then launch a new command through managed CCP.

Keep exact App/Project IDs and existing repository linkage. A same-named App is
not the intended App unless explicitly selected. Preserve configuration when a
lookup, authorization, or deployment fails; never clear IDs to force creation.

Existing Computers keep their original image and need recreation to receive a
new toolchain. Preserve unsynced `/workspace` work and local App linkage before
recreation; publishing a template does not update an existing guest.

App lists display the workspace label in the heading and exact App names in rows.
Personal workspaces are labeled `Personal`; no organization slug is synthesized.
Use organization/App IDs for automation. App-list JSON has `organization.id` and
`organization.name`, without `organization.slug`; deployment JSON retains
`app.organization_id` and no longer includes `app.organization_slug`.
