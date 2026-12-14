# publish

Use this command only when the user requests this action, by name or in ordinary language. Being available, enabled, or read is not a request or authorization to act. Read any arguments from the user's message.

When the user explicitly requests publication (including “put it online”, /publish, or its /deploy alias), publish the current app through CCP. That request authorizes production publication of this app.
Read the installed ccp skill’s reference/deploy.md (mounted at /mnt/skills/ccp/reference/deploy.md on managed VMs) and follow the Cluster Apps instructions when this is an Apps session.
Inspect the exact App/org linkage and the diff. Run checks and ccp build before publishing.
For Apps, preserve and push any existing configured repository. Only when no repository is configured, create durable source with Forge; do not require the user to create a remote first. Missing GitHub credentials do not block Forge publication.
In managed Build, call prepare_publication before creating a new Forge repository. Check forge help and forge auth status using the managed VM credentials. Commit the validated source, create and check out main before forge repo create NAME, then return to the session working branch and push it too. Forge selects the checked-out branch as its remote default. Preserve remotes and exclude secrets and generated output. If Forge itself fails, report its actual error.
Merge the intended changes into the Project base branch without force-pushing or bypassing required reviews. Reconcile conflicts and uncertain outcomes before retrying.
For a new App, CCP first deploy creates its App and Project in this session's organization and writes .ccp/config.json. Preserve existing linkage; do not invent a separate provisioning endpoint.
Deploy the exact checked merged revision with `BUILD_APP_DEPLOY_SOURCE_REQUIRED=1 ccp deploy --prod`, targeting the verified App/org. The environment prefix is required for source receipts, including reused Build sandboxes. For Apps, automatic source association follows the deployment. Retain linkage if association is pending; refresh the conversation to retry without redeploying. Verify the returned URL and report association separately from HTTP verification. Report the source commit, App and deployment IDs. Never infer success from a push or a timeout.
