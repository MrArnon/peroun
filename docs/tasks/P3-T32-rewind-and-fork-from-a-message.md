---
id: P3-T32
title: "Rewind and fork from a message"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T31]
test_commit: 695a03cdf69a52d2dd86b85ddc0f2c0102e1d5f2
feat_commit: bbf26e2c776fc1d2bf50cef0aa16f377abaf8c77
---

# P3-T32: Rewind and fork from a message

Lane F, second. Your messages show what they carried and offer rewind and fork. The core asks
and acts (P3-T24; mocked in tests).

## Files

- Modify: `app/ui/src/chat/MessageList.tsx`, `app/ui/src/chat/reducer.ts`,
  `app/ui/src/chat/ChatView.tsx`, `app/ui/src/chat/chat-extras.css`
- Create: `app/ui/src/chat/MessageActions.tsx`
- Tests: `app/ui/tests/rewind/message-actions.test.tsx`, `app/ui/tests/rewind/user-attachments.test.tsx`
- Changelog: `changelog.d/rewind-and-fork.added.md`

## Behaviour

- **What a message carried:** the reducer copies `uuid`, `images` and `files` of a `userPrompt`
  to its user item. ChatView's send fills them from the outgoing attachments: images as `{ name,
  mediaType, bytes, previewDataUrl }`, files and folders as `{ kind, name }`. Under the bubble's
  text, a list "Attachments" shows each: an image with its thumbnail when a preview is known, else
  the image glyph, and its name; a file or folder with its glyph and name. Items rebuilt from
  history (no preview) show names only.
- **Message actions:** a user item with a `uuid` has a button "Message actions" at the bubble's
  edge, shown on hover and on focus within the bubble, always reachable by Tab. It opens a menu
  (WAI-ARIA menu button: arrows, Home, End, Escape back to the button) with "Rewind files to
  here", "Fork from here" and "Fork and rewind files". A user item without a `uuid` has no button.
- **Availability:** while the session runs every item is `aria-disabled` and described by "Stop
  the agent first"; when it is closed, by "Restart the session first". Disabled items keep focus
  and do nothing.
- **Rewind files to here:** `agentRewindFiles(key, uuid)`. `cancelled` → nothing; `unavailable` →
  a chat notice with its `reason`; `rewound` → nothing more (the core adds the notice). A rejected
  call → a notice "Request failed: <message>".
- **Fork from here / Fork and rewind files:** `agentFork(key, uuid, false | true)`. `forked` →
  `onForked(session, <the item's text>)`; `cancelled` → nothing; `unavailable` → a notice with
  its reason. While a call is in flight the button is disabled and `aria-busy`.
- Text renders as text; thumbnails have `alt=""` beside their visible name. Initial JS grows by at
  most 0.5 KiB.

## Interfaces

```tsx
// app/ui/src/chat/MessageActions.tsx
export function MessageActions(props: {
  availability: "ready" | "running" | "closed";
  busy: boolean;
  onRewind: () => void;
  onFork: (rewindFiles: boolean) => void;
}): JSX.Element;
// MessageList gains:
//   messageActions?: { availability: "ready" | "running" | "closed";
//     onRewind(uuid: string): void; onFork(uuid: string, text: string, rewind: boolean): void;
//     busy: ReadonlySet<string> }
```

## Tests

`app/ui/tests/rewind/user-attachments.test.tsx`, through the reducer and `MessageList`:

- `prompt_fields_reach_the_item`: a `userPrompt` with `uuid`, one image and one folder → the user
  item holds them.
- `attachments_show_under_the_text`: the list "Attachments" shows the image thumbnail and its name
  and the folder's name.
- `history_items_show_names_only`: a `userPrompt` from history with `images` and no preview → the
  name, the image glyph, no `img`.
- `send_records_what_went`: through `ChatView`, sending text with an image and a file attachment →
  the dispatched `userPrompt` holds `images` (with the preview) and `files`.

`app/ui/tests/rewind/message-actions.test.tsx`, through `ChatView` with `agentRewindFiles`,
`agentFork` and `onForked` mocked:

- `actions_only_on_messages_with_ids`: a user item with a `uuid` has "Message actions"; one
  without has none; assistant items have none.
- `menu_keys`: the button opens a menu of the three items; ArrowDown, Home, End move; Escape
  returns focus to the button.
- `rewind_calls_the_core`: "Rewind files to here" → `agentRewindFiles("s-1", <uuid>)`; an
  `unavailable` answer with reason "No files changed since this message" → that notice in the chat.
- `cancel_adds_nothing`: a `cancelled` answer → no notice.
- `fork_hands_over_the_session_and_text`: "Fork from here" → `agentFork("s-1", <uuid>, false)`;
  `forked` → `onForked(<session>, "the message text")`. "Fork and rewind files" passes `true`.
- `running_and_closed_disable`: while running the items are `aria-disabled` with "Stop the agent
  first" and pressing one calls nothing; after `closed`, "Restart the session first".
- `busy_while_in_flight`: during an unresolved fork the button is disabled and `aria-busy`.
- `failure_becomes_a_notice`: a rejected `agentRewindFiles("boom")` → "Request failed: boom".

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/rewind`; they fail. Commit
  `test(P3-T32): …`.
- [ ] The reducer fields; the attachments under the bubble; `MessageActions.tsx`; the handlers in
  ChatView.
- [ ] The tests pass, and the existing chat and queue tests; `npm run --workspace app/ui
  typecheck`; `cargo xtask check`.
- [ ] Changelog fragment ("From any of your messages: rewind files to before it, fork the
  conversation there, or both. Rewinding asks first and lists the files.") and `feat(P3-T32): …`.
