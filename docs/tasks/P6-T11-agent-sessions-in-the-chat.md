---
id: P6-T11
title: "Agent sessions in the chat"
plan: plan-6-other-providers
status: done
depends_on: [P6-T02]
test_commit: cf9204f2ff2ec978301a1e141509595ea2556f27
feat_commit: 6d8f3f88b45ea0a03b54e9542d44b832567c99eb
---

# P6-T11: Agent sessions in the chat

Lane E. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 4, 6, 7 and 11. The chat folds
the new events, shows plans, the sign-in card and the agent's options, offers the agent's own
modes and models, and hides what the session cannot do.

## Files

- Modify: `app/ui/src/chat/{reducer,modes,modeCycle}.ts`,
  `app/ui/src/chat/{ChatView,MessageList,Composer,MessageActions,ContextBar,TasksSlot,
  ToolCard}.tsx`, `app/ui/src/agents/{AgentPlan,SignInCard,AgentOptions}.tsx` (the placeholders)
- Create: `app/ui/src/agents/chat.css`
- Tests: new `app/ui/tests/agents-chat/**`
- Changelog: `changelog.d/agent-sessions-chat.added.md` ("Other agents' plans, sign-in, modes,
  models and options show in the chat.")

## Behaviour

- **Reducer.** `toolUpdate` replaces the named tool item's `name` and `input` (an unknown id is
  ignored); `plan` keeps one plan item per turn, replaced by each later `plan` of the turn and
  removed by an empty one; `authRequired` adds a sign-in item (one at a time, a later one
  replacing it; `ready` removes it); `agentModes` keeps `agentModes: { current, modes, configId }
  | null` in the state; `error` keeps its `output` on the error item; `configOptions` keeps
  `options: ConfigOption[]`; `ready` keeps `features: Feature[] | null` (`null` when absent) and
  `agent`.
- **Plans.** `MessageList` renders a plan item through `AgentPlanSlot`. `AgentPlan({ entries })`
  is a list (`role="list"`): per entry a mark and its status as text ("Done", "In progress", "To
  do"), the content as text, and the priority for `high` as "High"; no colour alone; the list's
  heading "Plan".
- **Sign-in.** `MessageList` renders the sign-in item through `SignInSlot`. `SignInCard({ methods,
  onSignIn, onRetry })`: the heading "Sign in to the agent", per method its name, its description
  and "Sign in", except a method with `terminal: true`, which has no button (P6-S1's E1: four of the
  table's agents sign in only in a terminal); the line "Or sign in with the agent's own command in a
  terminal, then try again." and "Try again". `ChatView` passes `onSignIn(id)` →
  `agentAuthenticate(key, id)` and `onRetry()` → `agentAuthenticate(key, "")`. The call answers at
  once (the core does not wait for the sign-in), so from the click until the item is replaced (a new
  `authRequired`) or removed (`ready`), the buttons are disabled and the card says "Signing in…"; a
  call that fails re-enables them and shows its error under the card. The sidecar's "Signing in did
  not finish: …" arrives as an ordinary notice.
- **Agent output.** An error item with `output` shows a "Show output" button (`aria-expanded`)
  that opens the output under the message, as preformatted text (a text node), at most the 2,000
  characters it carries (masked by the sidecar, spec Decision 58).
- **Modes.** With `agentModes` in the state, the composer's mode control lists the agent's modes
  by name in their order, the current one checked, each description as its tooltip, in the
  neutral style (no mode colours), and the mode cycle key steps through them; picking one calls
  `agentSetAgentMode(key, id)`. Without `agentModes`, the default agent's modes stay as they are.
  An ACP session without modes shows no mode control.
- **Models.** The model picker shows the `models` event's values for any session, as today; for
  an ACP session its effort control is hidden (no `effort` feature).
- **Options.** With options in the state, the composer renders `AgentOptionsSlot` with every option
  except the one whose id is `agentModes.configId` (it fills the mode menu) and the first `select`
  of category `model` (it fills the model picker); `AgentOptions({ options, onChange })` is a menu
  button "Options" opening a menu (`role="menu"`): per `select` option a group with its values as
  radio items, per `boolean` a checkbox item, names and descriptions as text; a change calls
  `onChange`, which `ChatView` sends as `agentSetConfig(key, id, value)`; the answer arrives as a
  `configOptions` event.
- **Features.** With `features` not `null`, `MessageActions` hides rewind and fork unless
  `rewind` and `fork` are listed, `ContextBar` hides the MCP status unless `mcp`, the tasks strip
  hides unless `tasks`, the effort control hides unless `effort`, and the composer refuses images
  (with the line "This agent does not take images") unless `images`. `null` hides nothing.
- **Tool cards.** `ToolCard`'s summary uses `input.title` when none of its keys gave one; a string
  `input.note` shows in parentheses after the summary (`tool-note`); `Edit` draws a diff only when
  `old_string` or `new_string` is a string, and `Write` only when `content` is, so an `Edit` whose
  diff was left out draws none (P6-S1's E3, 50 B of initial JS measured). The
  card shows `Delete`, `Move`, `Search`, `Run`, `Think`, `Fetch`, `Mode` and `Tool` generically
  (it knows only the default agent's tools today); this task maps their icons where one matches
  (`Read`, `Edit`, `Write` and `MultiEdit` as today, `Search` as `Grep`'s, `Run` as `Bash`'s),
  else the default icon.
- The permission card shows no "Allow once" (and Enter does not allow) when the event carries
  `canAllowOnce: false` (spec amendment 1).
- All agent text (plan entries, method and option names, descriptions, mode names, tool titles)
  renders as text nodes, with bidirectional and zero-width characters shown by the existing
  visible-marks helper.

## Interfaces

From P6-T02: the event kinds and types of `agent-types.ts`, `agentSetAgentMode`,
`agentSetConfig` and `agentAuthenticate` (all three in the initial `api.ts`, spec Decision 60;
`ChatView` and the composer import nothing from `agents/agentsApi.ts`), the slot props. New:

```ts
// app/ui/src/agents/AgentPlan.tsx, SignInCard.tsx, AgentOptions.tsx (default exports)
export default function AgentPlan(props: { entries: PlanEntry[] }): JSX.Element;
export default function SignInCard(props: { methods: AuthMethod[];
  onSignIn(methodId: string): void; onRetry(): void }): JSX.Element;
export default function AgentOptions(props: { options: ConfigOption[];
  onChange(configId: string, value: string | boolean): void }): JSX.Element;
// chat state (reducer.ts) gains
//   agentModes: { current: string | null; modes: AgentMode[]; configId: string | null } | null;
//   options: ConfigOption[]; features: Feature[] | null;
//   agent: { name: string; version: string } | null;
// and items of kind "plan" ({ entries }) and "signIn" ({ methods }).
```

## Tests

`app/ui/tests/agents-chat/`, the reducer directly and the views against mocks of `api.ts` and
`agents/agentsApi.ts`:

- `chat_imports_no_lazy_wrappers`: rendering `ChatView` with a sign-in item and options, and
  clicking "Sign in", "Try again" and an option, never loads `agents/agentsApi.ts` (its mock
  module records that it was not imported), and the calls reach `api.ts`'s mock.

- `tool_updates_replace_the_items_name_and_input`: a `toolUpdate` changes the card's name and
  summary; an unknown id changes nothing.
- `tool_card_summary_falls_back_to_the_title`: a `Tool` with only `title` shows the title.
- `tool_card_shows_the_note_and_no_empty_diff`: an `Edit` with `file_path`, `note` "diff too
  large to show" and no strings shows the path, "(diff too large to show)" and no diff; a
  `MultiEdit` with `note` "and 1 other file" shows both its diffs and the note.
- `acp_diffs_render_in_the_diff_view`: `Edit`, `Write` and `MultiEdit` inputs from the spec's
  mapping open the lazy diff view with their texts.
- `plans_show_entries_with_status_text`: each status's text and mark; "High" for high priority.
- `plans_replace_the_last`: a second `plan` replaces the first in place; an empty one removes it.
- `sign_in_card_lists_methods`: names, descriptions, one "Sign in" each and "Try again"; a
  method with `terminal: true` shows its name and description and no "Sign in".
- `sign_in_and_try_again_call_the_core`: `agentAuthenticate` with the method's id, and with "";
  after the call has answered, the buttons stay disabled with "Signing in…" until a new
  `authRequired` (enabled again) or `ready` (the card gone); a rejected call shows its error and
  re-enables them.
- `agent_output_opens_on_demand`: an `error` with `output` holding `<img>` shows "Show output",
  collapsed; opening it shows the text inert; an `error` without `output` has no button.
- `agent_modes_fill_the_mode_menu`: the agent's modes by name, the current checked, neutral style;
  the cycle key steps through them.
- `picking_an_agent_mode_calls_the_core`: `agentSetAgentMode(key, id)`, never `agentSetMode`.
- `model_picker_uses_agent_models`: a `models` event of an ACP session fills the picker; no effort
  control shows.
- `options_menu_lists_select_and_boolean_options`: groups with radio items, checkbox items; the
  option named by `agentModes.configId` and the first `model` select are left out, while a second
  `model` select and a `mode` option with `configId: null` stay; menu roles and keys.
- `option_changes_call_the_core`: `agentSetConfig(key, id, value)` for a value and a boolean.
- `features_hide_unsupported_actions`: with `features: ["images"]`, rewind, fork, MCP status, the
  tasks strip and effort are hidden; images are taken.
- `ready_without_features_keeps_everything`: a default-agent `ready` hides nothing.
- `agent_text_is_inert`: plan entries, method and option names and tool titles with `<script>`,
  `<img onerror>`, an ANSI escape and U+202E render as text with the visible mark.
- `agent_plan_sign_in_and_options_are_lazy`: each module loads only when its item or menu first
  shows.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check` (the bundle gate within the plan cap).
- [ ] Changelog fragment; commit `feat(P6-T11): …`; review; set this task `done`.
