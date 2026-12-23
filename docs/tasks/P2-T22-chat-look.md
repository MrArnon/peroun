---
id: P2-T22
title: "Chat look"
plan: plan-2b-design-pass
status: in-progress
depends_on: [P2-T19]
test_commit: 21b3bd9
feat_commit: null
---

# P2-T22: Chat look

**Files:** `app/ui/src/chat/{MessageList.tsx,ToolCard.tsx,ToolGroup.tsx,group.ts,DiffView.tsx,
ChatView.tsx,*Card.tsx}`, `app/ui/src/App.css`; Tests: `app/ui/tests/chat-look/*.test.tsx`.

**Interfaces:** `group.ts` exports `groupItems(items: ChatItem[]): RenderRow[]` where `RenderRow`
= `{ kind: "item"; item: ChatItem } | { kind: "readGroup"; items: ToolItem[] }`; read-only tools
are `Read`, `Glob`, `Grep`, `LS`; a group forms from two or more consecutive read-only tool items;
pure and memoizable by input identity. A group row is a button named "Read <n> files" when all are
`Read`, else "<n> lookups"; `aria-expanded`; expanding lists each item's tool row. Tool rows show
the tool name and summary (existing names kept) with a status icon labelled "Running", "Done" or
"Failed". User messages render with `data-role="user"`, assistant with `data-role="assistant"`;
thinking is a collapsed disclosure button "Thinking".

**Behaviour:** The message column is centred with max width 760 px. Cards keep all existing
buttons and names; one button per card is primary (`data-variant="primary"`): Allow once,
Submit, Approve. The header shows the title, the repository's last segment and branch when known,
and the profile pill only when not the default.

**Tests:** `group_items_two_or_more_consecutive_reads`, `group_breaks_on_other_items`,
`group_is_stable_for_same_input` (same array → same rows identity per row), `read_group_names`,
`tool_row_status_labels`, `user_and_assistant_roles`, `thinking_collapsed_by_default`,
`primary_button_per_card`, `header_hides_default_profile`.
