# publish

Use this command when the user requests production publication, including
“put it online”, /publish, or its /deploy alias. For a local preview, use ccp dev.

1. Inspect the intended project folder and its CCP linkage. For an existing App,
   verify the exact App ID and organization. For a new App, confirm the target
   organization from the session or CCP context. Resolve ambiguity before deploying.
2. Run the project's relevant checks and ccp build. Follow any release process
   the project requires. CCP captures editable deployment source from the working
   folder, including local edits.
3. Run ccp deploy --prod from that folder in the verified organization. First
   deployment creates the App and Project and records their linkage. Preserve
   that linkage for later deployments.
4. Verify the returned hosted URL and report the App and deployment IDs. If the
   result is uncertain, inspect deployments with ccp ls in the linked folder
   before retrying.

See the installed CCP skill's reference/deploy.md for deployment and recovery details.
