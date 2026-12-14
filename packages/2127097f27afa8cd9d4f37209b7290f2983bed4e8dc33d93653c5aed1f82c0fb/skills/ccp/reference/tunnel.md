# Tunnels

## Temporary previews

Run `ccp tunnel 3000` to expose HTTP on 127.0.0.1:3000 publicly. For private
browser previews use `ccp tunnel 6080 --protected --expires 1h`. The entire
link grants access, including WebSockets. Never log it or strip its fragment.
The origin must enforce read-only access if needed. Stop with Ctrl+C.
Temporary URLs expire after at most 24 hours and change on each run.

## Named tunnels

Use `ccp tunnel 3000 --name webhook` for a stable public URL. Add `--install`
for Linux systemd. Named tunnels require the origin to protect private data.

Use the active organization or pass `--org-id "$ORG_ID"`. A project is optional.
In a terminal, `ccp tunnel create` prompts for a name and prints a suggested
command. In scripts, supply the name explicitly. Creating a tunnel reserves a
URL without starting a connector. Running a new name reserves it automatically.

To group a tunnel with a project, pass `--project-id "$PROJECT_ID"` on creation
or run `ccp tunnel set-project webhook --project-id "$PROJECT_ID"` later.
Use `ccp tunnel set-project webhook --clear` to detach it without changing the URL.

```sh
ccp tunnel create webhook
ccp tunnel run webhook --origin http://127.0.0.1:3000
```

Supply an HTTP origin without a path, query, fragment or embedded credentials.
Check the public URL against a known response from the origin. Save the
enrollment ID if you need to revoke this connector later. Stopping the process
leaves its enrollment and hostname in place.

## Start at boot on Linux

Use an authenticated administrator shell on a host with systemd 250 or later
and a CCP build that lists `set-project` in `ccp tunnel --help`.

```sh
ccp tunnel service install webhook --origin http://127.0.0.1:3000
```

The service uses a separate key and starts without an interactive login. Check
the printed unit with `systemctl status` and verify the public URL. After an
interrupted update, repeat install with the desired origin.

## Check connectivity and rotate a key

Run `ccp tunnel status webhook` to check for a recent relay observation from
any active connector and see the last observation time. On Linux, run as an
administrator to include the local service state and a TCP check of its origin.
Use `--origin http://127.0.0.1:3000` to probe a specific address instead.
Check the public URL separately to verify HTTP delivery.

To rotate this host's key, repeat the matching `run` or `service install`
command with `--rotate`. The previous enrollment is revoked and active
requests can be interrupted. Save the new enrollment ID. After an interrupted
rotation, repeat the command without `--rotate` to resume any pending change.

## Remove access

To stop the service, revoke its enrollment and remove its key, run
`ccp tunnel service uninstall webhook` on that host in the same organization and
environment. Retry after restoring management access if revocation fails.

To disconnect a specific connector remotely, run
`ccp tunnel revoke webhook "$ENROLLMENT_ID"`. Its certificate can no longer
enroll. Other enrollments can still serve the same hostname.
