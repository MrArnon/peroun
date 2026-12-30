---
id: P10-T14
title: "Plan feedback, tool details and task chips"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: acdba2e8ec7ff10de17d97f15a3e47512d9311f4
feat_commit: 71e7fcde4318ba1e5fc8f0ddda82f25fecb5237f
---

# P10-T14: Plan feedback, tool details and task chips

Lane H. Spec: Goals 1, 9 and 14, Research R1 and R9, Sections 1, 9 and 14, Decisions 24, 27 and
32. The owner's bug: the plan card's feedback box has no visible way to send. Their asks: tool rows
unfolded on request, and a stop from a task's chip.

## What the code does today

`PlanCard.tsx` sends the typed text only through "Keep planning", which says nothing about sending,
and Enter adds a line. Every tool row and group starts folded, with no setting and no turn-wide
action. A task chip only opens the panel.

## Files

- Modify: `app/ui/src/chat/{PlanCard,ToolCard,ToolGroup,MessageList}.tsx`,
  `app/ui/src/chat/{tool-card,chat-extras}.css`, `app/ui/src/chat/tasks/{TasksBar,TasksPanel}.tsx`,
  `app/ui/src/chat/tasks/tasks.css`, `app/ui/src/workspace/SettingsView.tsx`
- Create: `app/ui/src/chat/toolFold.ts`
- Tests: new `app/ui/tests/{p10-plan-card,p10-tools,p10-chips}/**`; existing tests that expect the
  second button's old label only are changed in `test(P10-T14)` with the reason in the message
- Changelog: `changelog.d/plan-feedback-send.fixed.md`, `changelog.d/tool-details-unfold.added.md`,
  `changelog.d/task-chip-stop.added.md`

## Behaviour

- **Plan card.** The second button reads "Keep planning" while the box is empty and "Send and keep
  planning" once it holds text (trimmed); either answers `{ kind: "plan", approve: false,
  feedback? }` as today. Enter in the box sends when it holds text and no input method is composing
  (`isComposing`); Shift+Enter adds a line; Enter in an empty box does nothing. Under the box, as
  its
  description: "Enter sends this to the agent and it keeps planning. Approve does not send it."
  "Approve" is unchanged.
- **The setting.** Settings gains a "Chat" group with "Show tool details unfolded" (off by default),
  stored as the notification switches are (`toolFold.ts`: `unfoldedByDefault()`,
  `setUnfoldedByDefault(on)`, key `peroun.tools.unfolded`; a storage that throws reads as off). On,
  every tool row and group mounts open; its own toggle still folds it.
- **The turn action.** The message list groups items into turns (from one of the owner's messages
  to the next). A turn holding a tool row or group, finished or running, shows a small button
  "Unfold all tool details" (or "Fold all tool details" while the turn is unfolded) at its first
  tool row and at its end, which sets every row and group of that turn, rows that arrive later in a
  running turn included, for the window's life (`useTurnFold(turnKey)`, in `toolFold.ts`; the
  button's code in the lazy `chat/turnFold.tsx`); a row toggled by hand afterwards keeps its own
  state until the next turn action. Permission cards do not change. Plan 9's diff loading on first
  open holds.
- **Chips.** Each running chip gains, after its time, a stop button: an icon, the name "Stop
  `<chip label>`", a 24 px target, `agentStopTask(sessionKey, taskId)` as the panel's "Stop"; the
  chip's body still opens the panel at the task; a failure says "Could not stop the task." in the
  bar's status line. The stop button sits beside the chip's button, never inside it.
- Budgets: the first chunk grows by at most 100 B (the fold reading in `ToolCard`, the turn
  button); the button's code and the setting live in lazy chunks where they can (`SettingsView`).

## Interfaces

```ts
// chat/toolFold.ts
export function unfoldedByDefault(): boolean;
export function setUnfoldedByDefault(on: boolean): void;
export function useTurnFold(turnKey: string): { open: boolean | null; toggle(): void };
  // null: no turn action yet, rows follow their own state and the default
export const agentStopTask: (key: string, taskId: string) => Promise<void>;   // api.ts (today)
```

## Tests

UI, `app/ui/tests/p10-plan-card/`: `typed_feedback_sends_and_keeps_planning`,
`the_button_label_follows_the_box`, `enter_sends_shift_enter_breaks`,
`composing_enter_does_not_send`,
`the_hint_names_where_text_goes`.

UI, `app/ui/tests/p10-tools/`: `the_setting_unfolds_every_row`,
`turn_action_unfolds_and_folds_its_turn`, `a_running_turn_has_the_action_at_its_first_row`,
`groups_follow_the_turn_action`, `permission_cards_unchanged`.

UI, `app/ui/tests/p10-chips/`: `a_chip_stops_its_task`, `the_chip_body_still_opens_the_panel`,
`a_failed_stop_says_so`, `stop_buttons_are_named`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T14)`.
- [ ] Implementer until green; the first chunk within 100 B; `cargo xtask check`; `feat(P10-T14)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
