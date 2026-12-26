## Environment variables on dev VMs

`ccp env` manages VM-level environment variables for development VMs. It does
not mutate already-running process environments.

```sh
ccp env list --vm <vm_id> [--json]
ccp env get KEY --vm <vm_id> [--reveal]
ccp env set KEY=VALUE --vm <vm_id> [--visibility plaintext|sensitive]
ccp env unset KEY --vm <vm_id>
ccp env refresh-system --vm <vm_id>
```

Visibility:

- `sensitive` is the default; list output masks the value.
- `plaintext` can be listed and retrieved without `--reveal`.

Reserved prefixes are blocked for user env: `GH_`, `GIT_`, `CCP_`, `CLUSTA_`.
System/session sources own those names.

Run `ccp env refresh-system` after linking GitHub or changing credentials.
If a command returns `runtime_environment_unavailable`, wait for the update
to take effect and retry.

Refreshing an unlinked GitHub account removes its saved credentials and Git
identity. Refresh preserves user variables, provision values and CCP credentials;
a provider failure leaves the previously published environment intact. Project
repository credentials remain under Project ownership and cannot be replaced by
personal `refresh-system` calls.

Important distinction: compute deployment env (`ccp compute deploy --env` and
`cluster.toml [env]`) is workload env. `ccp env` is VM-level env for dev VMs.
