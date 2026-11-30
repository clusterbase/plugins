---
name: plugin-management
description: "Discover and recommend installable plugins when asked about plugins or when existing tools lack a needed capability; request explicit organization installation approval."
---

# Plugin management

Use existing built-in tools and connected capabilities first. When the user asks
about plugins, or missing external capabilities would materially help their task,
use `list_available_plugins_to_install` to search the admitted catalog by concise
name, provider, or capability terms. For vague requests such as "something about
design", clarify interface design versus graphics as needed, and search real
catalog results. Do not invent candidates or infer availability from local files.

An empty query with `truncated: false` returns the complete admitted catalog.
If every supported result is already installed, report that no uninstalled
candidate is available and stop discovery. Narrower searches cannot reveal more
plugins. Queries match names and capabilities, not installation status; do not
search for terms such as "uninstalled supported plugin".

Recommend the smallest useful set, usually one plugin. Explain its capability and
organization-wide effect. Use the returned exact plugin ID and revision with
`request_plugin_install`; never provide a URL, fabricate metadata, or invoke shell
installation as a fallback. The tool requests explicit consent for one revision.

Installed plugins do not need reinstalling. For different
installed revisions, direct the user to `/plugins`. Unsupported packages cannot
be installed through this workflow. If discovery fails, explain that it is
unavailable; do not describe failure as an empty catalog.

Respect denial and cancellation; do not request the same plugin again unless the
user asks. A failed or uncertain request is not an installation receipt. For an
unknown outcome, inspect `/plugins` before any further installation request.
Headless and child sessions cannot approve installation; direct the user to
interactive root chat. Plan mode permits discovery only.

A successful installation adds the plugin to the organization. Activation
runs on the next user turn; do not claim its tools are callable immediately.
For a plugin's `required_services`, offer `request_service_connection` using the
exact service ID and a concise reason. This asks for consent and displays an account
setup link the user can open on another device. Never ask for passwords, tokens, or authorization
codes in chat, and never supply a URL or use shell for account setup. The CLI
waits automatically for server-confirmed connection, with a ten-minute limit.
`timed_out` is unconfirmed setup, not success. Respect denial
or cancellation and do not repeat requests unless the user asks. `connected` and
`already_connected` confirm account connection only; MCP tools refresh next user
turn and provider tool access is not yet verified. `/mcp` remains available for
manual setup and troubleshooting.
