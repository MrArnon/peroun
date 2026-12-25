---
id: P3-T31
title: "Queued messages"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: 9a216d31c761b9048af7a6d5fccb51783d4717a6
feat_commit: 493c7b2e270dc3c876d83c67223b61bac447550e
---

# P3-T31: Queued messages

Lane F, first. A message sent while the agent works waits in a queue shown above the box, with
edit and remove, and goes when the agent is next ready.

## Files

- Modify: `app/ui/src/chat/ChatView.tsx`, `app/ui/src/chat/reducer.ts`,
  `app/ui/src/chat/sessionStore.ts`
- Create: `app/ui/src/chat/queue.ts`, `app/ui/src/chat/QueueList.tsx`,
  `app/ui/src/chat/chat-extras.css`
- Tests: `app/ui/tests/queue/queue-store.test.ts`, `app/ui/tests/queue/queue-view.test.tsx`
- Changelog: `changelog.d/queued-messages.added.md`

## Shapes

From P3-S2 K5 and K7 (`docs/spikes/s5-composer-probe.md`): a message pushed to the agent during a
turn is folded into it at the next tool round, gets no answer of its own and no file checkpoint,
so the queue stays in the window and sends only when the session is not running. The agent also
starts turns by itself after a background task ends; the core reports those as `running`
(P3-T24), so the queue waits for them like any turn.

## Behaviour

- **When a message queues:** ChatView's `onSend` queues the message when the session is running
  or the queue is not empty, and sends it at once otherwise. A full queue (10) refuses it: `onSend`
  returns `false` (the composer keeps the text) and a polite status says "Up to 10 queued
  messages."
- **The list:** above the composer, a list "Queued messages". Each row: the word "Queued", the
  text on one line (cut with an ellipsis, full text in `title`), "+N attachments" when it has any,
  and the buttons "Edit queued message" and "Remove queued message" (each described by the row's
  text). The list is absent when the queue is empty.
- **Edit:** the row becomes a text field labelled "Queued message" with "Save" and "Cancel";
  Enter saves, Escape cancels; saving empty text with no attachments removes the row. Focus moves
  to the field and back to the row's Edit button.
- **Remove:** drops the row; its attachments are released with `attachmentRemove`.
- **Taking the next one:** when the session goes from running to not running, its last turn ended
  without error, no request card is pending and the session is open, the first queued message is
  sent (the same path as a direct send, with a new message id) and "Sending queued message" is
  announced.
- **Pausing:** a turn that ended with an error (a Stop ends that way) or a failed prompt pauses the
  queue. The list then shows "Queue paused" with "Send next" (sends the first one now, and resumes
  the queue) and "Clear" (removes all, releasing their attachments). Stop never sends a queued
  message.
- **Restart:** `ChatStore.carry` moves a session's queue to the restarted session, paused.
- The queue is in memory only (a reload loses it, as the spec records). "Message queued" is
  announced when a message joins.
- Initial JS grows by at most 0.4 KiB.

## Interfaces

```ts
// app/ui/src/chat/queue.ts
export const MAX_QUEUED = 10;
export type Queued = { id: string; message: OutgoingMessage };
export type QueueState = { items: Queued[]; paused: boolean };
export function queueOf(key: string): QueueState;
export function enqueue(key: string, m: OutgoingMessage): boolean;   // false when full
export function updateQueued(key: string, id: string, text: string): void;
export function removeQueued(key: string, id: string): Queued | null;
export function takeNext(key: string): Queued | null;
export function setPaused(key: string, paused: boolean): void;
export function clearQueue(key: string): Queued[];
export function moveQueue(from: string, to: string): void;            // the moved queue is paused
export function useQueue(key: string): QueueState;
// reducer.ts: ChatState gains lastTurn?: "ok" | "error"; set by turnEnd (isError → "error")
// and by promptFailed ("error"); a new userPrompt clears it.
```

## Tests

`app/ui/tests/queue/queue-store.test.ts`:

- `enqueue_until_full`: ten `enqueue` calls answer true, the eleventh false.
- `take_edit_remove`: `takeNext` gives the oldest; `updateQueued` changes its text;
  `removeQueued` answers the removed one.
- `move_pauses`: `moveQueue("s-1", "s-2")` → `s-2` has the items and `paused: true`; `s-1` empty.
- `last_turn_in_state`: `turnEnd` with `isError: false` sets `lastTurn: "ok"`, with `true`
  `"error"`; `promptFailed` sets `"error"`; a `userPrompt` clears it.

`app/ui/tests/queue/queue-view.test.tsx`, through `ChatView` with a shared `ChatStore` and
`agentPrompt`, `agentInterrupt` and `attachmentRemove` mocked:

- `send_while_running_queues`: after a `userPrompt` (running), typing "next" and Enter → no second
  `agentPrompt`; a row "Queued" with "next"; "Message queued" announced.
- `next_goes_when_the_turn_ends`: then `turnEnd { isError: false }` → `agentPrompt` with "next" and
  a new uuid; the row goes; "Sending queued message" announced.
- `order_is_kept`: two queued, two turns → sent in order, one per turn end.
- `pending_request_holds_the_queue`: a pending permission card when the turn ends (as a
  restored history can show) → nothing sent until it is answered and a later turn ends.
- `stop_pauses_and_sends_nothing`: "Interrupt" then `turnEnd { isError: true }` → no send; "Queue
  paused" with "Send next" and "Clear"; "Send next" sends the first and resumes.
- `edit_and_remove`: Edit → a field "Queued message" with the text; change and Enter → the row
  shows the new text; Remove on a row with one attachment → `attachmentRemove("s-1", <id>)`.
- `full_queue_keeps_the_text`: ten queued, an eleventh send → the box still holds its text and
  "Up to 10 queued messages." is shown.
- `idle_with_a_queue_appends`: a paused queue while idle and a new send → it joins the end, no
  direct send.
- `closed_session_sends_nothing`: `closed` while items wait → none sent.
- `queued_text_is_inert`: `<b>x</b>` shows as text.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace app/ui test:run -- tests/queue`; they fail. Commit
  `test(P3-T31): …`.
- [ ] `queue.ts`; `lastTurn` in the reducer; `carry` moves the queue; `QueueList.tsx`; ChatView's
  send, effect and announcements.
- [ ] The tests pass, and the existing chat tests; `npm run --workspace app/ui typecheck`;
  `cargo xtask check`.
- [ ] Changelog fragment ("Messages sent while the agent works wait in a queue you can edit; the
  next one goes when the agent is ready.") and `feat(P3-T31): …`.
