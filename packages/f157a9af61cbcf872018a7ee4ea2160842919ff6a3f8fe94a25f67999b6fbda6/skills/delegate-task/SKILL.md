---
name: delegate-task
description: Delegate coding tasks to Cluster sandbox workers with ccp, retrieve patches, integrate results from a shared Git commit, resolve conflicts locally, and test the combined change.
---

# Delegate a coding task

Use the parent's installed `ccp` CLI and the requested Cluster context and organization. A Codex worker reads its `CODEX_API_KEY` from the user's private worker vault. Pass the vault ID via `CCP_CODEX_VAULT_ID` or `--vault-id`. Keep credentials out of task briefs and snapshots. Use existing task IDs to resume work without launching new workers.

## Choose what to share

For a clean checkout, pin the full commit once. Use an HTTPS GitHub repository the workers can clone. Submit each task separately from that same base before waiting. Give each worker its own brief, acceptance criteria and any relevant decisions via `--task-context`. Keep the base, context, briefs and receipt IDs together.

```sh
base=$(git rev-parse HEAD)
ccp --context "$context" task delegate "$brief" --worker codex --org-id "$org" \
  --repo "$repo" --commit "$base" --json > "$receipt"
task_id=$(jq -er .task_id "$receipt")
```

For a dirty checkout, use `--source .` from its root in place of `--repo` and `--commit`. Tracked changes enter the snapshot. Add `--include RELATIVE_FILE` for each selected nonignored untracked file. Review the digest and paths at the interactive prompt. Keep the run ID even if the launch response is interrupted. Check its result before considering another submission.

## Retrieve and integrate results

Poll `ccp --context "$context" task result "$task_id" --json` while the status is `requested`, `starting`, or `running`. Inspect each worker's terminal status and reply. Only integrate successful work.

For a snapshot or a single patch, use `ccp --context "$context" task result "$task_id" --patch "$patch"` with a new destination file. Review the diff and run `git apply --check "$patch"` against the original source state before applying it.

For successful workers from one clean commit, use Git 2.38+ with a configured commit identity. Choose a new branch and a new worktree path outside the source checkout. Pass the task IDs in the intended merge order.

```sh
report=$(mktemp)
if ccp --context "$context" task integrate "$task_a" "$task_b" --source . \
  --base "$base" --branch "$branch" --worktree "$worktree" --json > "$report"; then
  jq '{branch, worktree, head}' "$report"
elif jq -e '.status == "conflict"' "$report" >/dev/null; then
  jq '{task_id, conflicted_files}' "$report"
  jq -r '.recovery[]' "$report"
else
  exit 1  # Read the CLI error on stderr.
fi
```

On conflict, follow the reported recovery steps one at a time. They create the integration worktree and replay the local worker commits. At the edit step, inspect both sides of each listed file against the briefs and tests. Preserve compatible behaviors. If the requirements contradict each other, ask the parent user which behavior should win. Stage the resolved files, complete the merge and apply any remaining commits in order.

Run the repository's test command in the checkout containing the combined change. Include the workers' regression tests and check how the edits interact. Report the branch or patch, resulting commit where applicable, and observed test results.
