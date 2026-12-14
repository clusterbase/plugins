---
name: cluster-apps
description: Find a user's Cluster Apps, open an existing app's source, or create and preview a new app on the active device or VM using CCP.
---

# Cluster Apps

Use the shell on the user's selected device or VM. Keep the current CCP context
and organization throughout the task. An Apps mention alone selects this
workflow. Use the user's request to decide whether to list, edit, or create.

## Find an app

Run `ccp ls --org-id "$ORG_ID" --all --json` from a directory outside any CCP
project (a fresh temporary directory works). Inside a linked project, CCP lists
deployments instead. Use the selected organization's ID, or omit `--org-id`
to use CCP's organization selection when none was supplied. Verify the returned
organization. Search the entire `apps` array by ID, name, URL, or domain.

Honor a selected App ID exactly. For a name with multiple matches, show the
matching names and URLs and ask which one to open. For an empty list or a
missing match, report that result and offer creation. On a CCP error, report
the failed lookup. A discovery request ends with the results.

## Open existing source

Continue in the current working copy when its CCP linkage matches the selected
App and organization. Preserve edits across turns.

When the source is missing, run `ccp app clone "$APP_ID"` from a clean location
in the active workspace.
Record the deployment CCP selected and verify the restored directory is linked
to the requested App and organization before editing there.

If the deployment has no retained source, explain that a fresh deploy from
the original project folder enables recovery. Leave existing files intact and
wait for the user's direction. If CCP lacks the clone command, report that the
VM or device needs a CCP version with app clone support.

## Create and preview

For a requested new app, choose an unused name under the selected workspace.
Run `ccp init NAME --template TEMPLATE --yes` with the appropriate template
(blank, react, static, or api). In managed Build, use /workspace as the parent.
Implement the request inside the new project. Run the project's checks and `ccp build`. Start `ccp dev`, verify the
served page, and show its local preview (use show_preview when available).

## Publish

When the user requests publication, use the Clusterbase CLI plugin's `/publish`
command when available. With CCP alone, verify the intended App and organization,
run the project checks and `ccp build`, then run `ccp deploy --prod` from the
verified folder. Verify the hosted URL and report the App and deployment IDs.
If the result is uncertain, check deployment state before retrying.
