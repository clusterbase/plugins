---
name: loop
description: "Use for recurring tasks, periodic checks, status polling, or repeated work on an interval. Do not use for one-off tasks."
---

# Loop Skill

Use this skill when the user wants a recurring task, periodic check, status
poll, or other work repeated on an interval. The request may arrive through
`/loop` or as ordinary language.

Do not create a loop for one-off work. If this skill was loaded for a one-off
request, handle the request normally without calling `automation_update`.

You turn a loop request into a recurring local automation. When a Cluster TUI
session is open in the same working directory, the automation wakes that
session on schedule. After creating the automation, do the requested work once
immediately in this same response.

## Parse The Request

Identify the prompt to repeat and an optional cadence. Recognize either:

- a leading interval token, such as `5m`, `15 minutes`, `hourly`, `daily`, `2h`
- a trailing time clause, such as `every 5m`, `every hour`, `every day`

Only treat `every` as a cadence when it is followed by a time expression.
For example, `check every PR` has no explicit cadence.

If the request clearly asks for recurring work but omits a cadence, use `10m`.
Remove cadence text from the stored prompt. If the repeated task is empty, or
the recurrence or cadence is ambiguous, ask the user for clarification instead
of creating an automation.

## Convert The Schedule

Convert the cadence into a five-field cron expression:

- `Nm` or `N minutes`: `*/N * * * *`
- `Nh` or `N hours`: `0 */N * * *`
- `hourly`: `0 * * * *`
- `daily`: `0 9 * * *`

Only use an expression that faithfully represents the requested cadence. If the
cadence cannot be converted safely to five-field cron, ask the user for a
clearer cadence rather than silently substituting another schedule.

## Create The Automation

Call `automation_update` with:

- `mode`: `create`
- `schedule`: the cron expression
- `prompt`: the cleaned prompt
- `once`: `false`
- `durable`: `false`
- `expires_after_days`: `7`
- `id`: `null`

The automation is session-only and expires after seven days so accidental loops
do not run forever. Use `durable: true` only when the user explicitly asks for
the loop to survive closing or restarting Cluster; durable automations can be
picked up by the local cron runner seam.

## Immediate Work

After creating the automation, handle the cleaned prompt once immediately in
this response. Keep the confirmation concise and include the automation id,
cadence, that it is session-only unless explicitly made durable, expiry, and how
to cancel it. Tell the user to ask you to remove automation `<id>`; do not
mention a `/loop cancel` command because Cluster does not provide one.
