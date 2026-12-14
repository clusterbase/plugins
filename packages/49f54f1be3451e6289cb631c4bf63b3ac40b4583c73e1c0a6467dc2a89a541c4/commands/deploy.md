# deploy

Use this command only when the user requests this action, by name or in ordinary language. Being available, enabled, or read is not a request or authorization to act. Read any arguments from the user's message.

Deploy the current web project through CCP.

Instructions:
1. Identify the current project directory and read the installed ccp skill’s reference/deploy.md (mounted at /mnt/skills/ccp/reference/deploy.md on managed VMs) before taking action. Preserve its established structure and tooling.
2. Inspect cluster.toml and the existing local App/org linkage using the runbook. Resolve the intended App and organization, respecting explicit user target arguments. Never deploy to an unrelated App: an unlinked project's same-name match is not proof of ownership or intent. If the target is ambiguous, ask before deploying; do not delete linkage or silently create a replacement App.
3. Run ccp build and relevant project checks, and resolve failures before deploying.
4. Create a hosted preview with ccp deploy by default. Only an explicit --prod argument authorizes publishing to production with ccp deploy --prod. Resolve target arguments first and pass the intended App/org IDs explicitly where available. Do not infer production from a branch name or existing production deployment.
5. Inspect deployment state before retrying an uncertain result; a timeout does not prove the deployment failed. Use ccp list and the runbook to identify the attempted deployment rather than blindly creating another.
6. After deployment, verify the returned URL with an HTTP request and browser tools when available. Report the working hosted URL or the actionable failure, without claiming success from CLI output alone. This hosted preview is separate from the VM development preview shown by show_preview.
