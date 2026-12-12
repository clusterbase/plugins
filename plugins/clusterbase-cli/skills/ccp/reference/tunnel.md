# Named tunnels

A named tunnel forwards public HTTPS requests to an HTTP origin. Anyone with the
URL can reach the origin. Check that the user wants it public and that the
origin protects private data. The selected environment must provide a tunnel relay.

## Run in the foreground

Use a linked project or pass `--project-id "$PROJECT_ID"` on each command.
Reserve the name once, then start the connector on the origin host.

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
and the matching connector installed at `/usr/local/bin/clusterbase-tunnel`.

```sh
ccp tunnel service install webhook --origin http://127.0.0.1:3000
```

The service uses a separate key and starts without an interactive login. Check
the printed unit with `systemctl status` and verify the public URL. After an
interrupted update, repeat install with the desired origin.

## Remove access

To stop the service, revoke its enrollment and remove its key, run
`ccp tunnel service uninstall webhook` on that host in the same project and
environment. Retry after restoring management access if revocation fails.

To disconnect a specific connector remotely, run
`ccp tunnel revoke webhook "$ENROLLMENT_ID"`. Its certificate can no longer
enroll. Other enrollments can still serve the same hostname.
