---
id: P2-T10
title: "Interaction cards"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T09]
test_commit: 32d39b5
feat_commit: null
---

# P2-T10: Interaction cards

**Files:** `app/ui/src/chat/{PermissionCard.tsx,QuestionCard.tsx,PlanCard.tsx,BlockedPrompt.tsx}`;
Tests: `app/ui/tests/chat/cards.test.tsx`.

**Behaviour:** Permission card: tool name, a readable summary of the input (Bash command, file path,
or JSON), buttons "Allow once", "Always allow" (only when `canAllowAlways`), "Deny" with an optional
message box; Enter = Allow once, Escape = focus Deny. Question card: one group per question
(header, question, options as radio or checkboxes for `multiSelect`, plus "Other" with a text box);
"Submit" sends `{ question: label or other text (multi: labels joined with ", ") }`. Plan card: the
plan as inert Markdown, "Approve" and "Keep planning" with a feedback box. Answered cards collapse
to one line with the choice; cancelled cards say "Cancelled". Blocked prompt: the prompt text, the
hook's reason, and "Edit and resend".

**Tests:** `permission_buttons_send_responses`, `always_allow_hidden_without_suggestions`,
`question_single_multi_and_other`, `plan_approve_and_reject_with_feedback`, `answered_card_collapses`,
`cancelled_card_shows_cancelled`, `blocked_prompt_edit_and_resend`.
