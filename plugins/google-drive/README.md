# Google Drive

Cluster-authored read-only research skill backed by Agents' `google-drive`
managed connector. Requires a separate Google Drive read-only OAuth grant;
Gmail authorization is insufficient. No tokens or remote MCP endpoints belong
in this package. Package selection uses the existing runtime capability rules.

The implementation was informed by the tool families in
https://github.com/piotr-agier/google-drive-mcp; no upstream source is bundled.
Drive REST execution and credential ownership remain in Agents.

Publish from an exact commit using `cluster-plugin import-native SOURCE COMMIT
plugins/google-drive STORE`. Deployment admission pins the resulting revision.
