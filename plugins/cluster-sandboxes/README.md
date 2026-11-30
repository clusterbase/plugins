# Cluster Sandboxes

This standalone package includes the delegation skill from Clusterbase CLI. Install either package to use the workflow.

Use the [delegate-task skill](skills/delegate-task/SKILL.md) to delegate from a dirty checkout or a pinned commit, retrieve worker patches, resolve conflicts and test the integrated result.

In Codex or Claude Code, install `cluster-sandboxes@clusterbase` from the Clusterbase marketplace. In Cluster Build, select `cluster/cluster-sandboxes` from the organization's plugin catalog. The parent shell must have `ccp task delegate` and `ccp task integrate` available. Start a new session after install.

To try it, give the parent the target context and organization, a Git commit and two task briefs. Ask it to delegate both tasks, integrate the results locally and run the project tests. To reuse existing results, give it the task IDs and original base SHA.
