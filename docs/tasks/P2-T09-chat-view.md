---
id: P2-T09
title: "Chat view"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T08]
test_commit: 395a7ee
feat_commit: null
---

# P2-T09: Chat view

**Files:** `app/ui/src/chat/{ChatView.tsx,MessageList.tsx,ToolCard.tsx,DiffView.tsx,Composer.tsx,reducer.ts}`;
Tests: `app/ui/tests/chat/{reducer.test.ts,ChatView.test.tsx}`.

**Interfaces (Produces):** `reduce(state: ChatState, event: AgentEvent): ChatState` (pure);
`<ChatView sessionKey title />`.

**Behaviour:** The reducer builds the transcript from events: `textDelta` appends to a streaming
message until `assistantMessage` with the same id replaces it; `toolUse` blocks become tool cards
that `toolResult` completes by id; requests become pending cards until answered or
`requestCancelled`; `promptBlocked` becomes a blocked-prompt item; `turnEnd` stops the running
state. Markdown rendering reuses the transcript's inert renderer. `Edit`, `MultiEdit` and `Write`
tool cards show a line diff (old_string/new_string; Write as all-added). The composer sends on
Enter, inserts a newline on Shift+Enter, is disabled while `closed`, suggests slash commands from
`ready.slashCommands` after `/`. An Interrupt button shows while running. The header shows the
permission mode (select: default, acceptEdits, plan; others shown read-only), the profile name and
the cwd.

**Tests:** reducer — `streaming_then_final_message`, `tool_result_completes_card_by_id`,
`parallel_tool_calls_complete_independently`, `blocked_prompt_item`, `request_lifecycle`,
`turn_end_clears_running`; view — `enter_sends_shift_enter_newline`, `interrupt_visible_while_running`,
`slash_suggestions`, `edit_tool_shows_diff`, `mode_select_calls_set_mode`, `composer_disabled_when_closed`.
