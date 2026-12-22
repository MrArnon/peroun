---
id: P2-T18
title: "Hook output in chat"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T09]
test_commit: 1d0b810
feat_commit: null
---

# P2-T18: Hook output in chat

**Bug:** a new session's chat shows the raw JSON that the user's SessionStart hooks print
(`{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"…"}}`). That output is
context for the agent, not a message for the user. Cause: the sidecar maps every `hook_response`
with output to a `notice` holding the raw stdout.

**Interfaces (Produces):** a new AgentEvent `{ kind: "hook"; event: string; name: string;
outcome: "success" | "error" | "cancelled"; message?: string; context?: string; output?: string;
exitCode?: number }`, in the sidecar protocol and in `app/ui/src/agent-types.ts`; a new ChatItem
`{ kind: "hooks"; entries: HookEntry[] }` where consecutive hook events merge into one item.

**Behaviour:**

- Sidecar mapping of `system/hook_response` (SDK fields `hook_name`, `hook_event`, `output`,
  `stdout`, `stderr`, `exit_code`, `outcome`): when `output` (else `stdout`) parses as a JSON
  object, `message` = its `systemMessage` (a string), `context` =
  `hookSpecificOutput.additionalContext` (a string); any other non-empty output is `output`
  (trimmed, at most 4,000 characters). For `error` or `cancelled`, `output` is the trimmed
  `stderr` (else stdout), at most 4,000 characters. `hook_started` and `hook_progress` map to
  `other`. The prompt-blocked path is unchanged.
- Chat: consecutive `hook` events become one `hooks` item. Successful entries render as one muted,
  collapsed line, "<n> hook(s) ran: <event names joined, deduplicated>", which expands to each
  entry's name, event and, when present, "Context for the agent" (the `context` text) or the
  `output` text, all rendered inertly (plain text, no Markdown, no links). A `message` always
  shows as a visible notice line, not collapsed. An entry with outcome `error` or `cancelled`
  shows as a visible warning line "<name> (<event>) failed" with its `output` under an expander.
  Nothing renders raw JSON.

**Tests:** sidecar — `session_start_context_maps_to_hook_context`, `system_message_maps_to_message`,
`plain_output_maps_to_output_truncated`, `failed_hook_uses_stderr`, `hook_started_maps_to_other`;
UI — `consecutive_hooks_merge_into_one_item`, `success_hooks_collapsed_with_summary`,
`expand_shows_context_as_plain_text`, `system_message_visible`, `failed_hook_shows_warning`,
`no_raw_json_rendered`.
