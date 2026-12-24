---
id: P2-T40
title: "Streaming replies"
plan: plan-2d-feedback
status: done
depends_on: [P7-T02]
test_commit: f85de55d210ee535d7233a41cd3d81014a404721
feat_commit: 3ed8894d545b40f94487cb8447e63a0da1e425df
---

# P2-T40: Streaming replies

Lane A, first task. Spec: `docs/specs/2026-12-24-feedback-pass.md` (Streaming). Plan:
`docs/plans/plan-2d-feedback.md` (Global Constraints apply).

## Root cause

The SDK's typings for `SDKAssistantMessage.message` say: "When streamed, content typically holds the
single block this message delivers and stop_reason is still null". A reply that thinks, then writes,
arrives as several assistant messages with the same `message.id`, one per content block, each after
that block's stream deltas. In 0.4.0:

1. The sidecar maps each of them to an `assistantMessage` holding only that one block.
2. The chat reducer replaces the reply with it (dropping the blocks shown before) and sets
   `streaming: false`.
3. Every later `textDelta` for that id hits the reducer's `!cur.streaming` guard and is dropped.

So text appears block by block when each block completes, and thinking never streams because
`thinking_delta` is not mapped. The first tests below reproduce this with synthetic frames.

## Files

- Modify: `sidecar/src/protocol.ts`, `sidecar/src/claude/map.ts`, `sidecar/src/claude/backend.ts`
- Create: `sidecar/src/claude/deltas.ts`
- Modify: `app/ui/src/agent-types.ts`, `app/ui/src/chat/reducer.ts`, `app/ui/src/chat/MessageList.tsx`
- Create: `app/ui/src/chat/preview.ts`, `app/ui/src/chat/stream.css` (imported by `MessageList.tsx`)
- Tests: `sidecar/tests/stream-merge.test.ts`, `sidecar/tests/stream-deltas.test.ts`,
  `app/ui/tests/streaming/reducer-stream.test.ts`, `app/ui/tests/streaming/stream-view.test.tsx`,
  `app/ui/tests/streaming/stream-css.test.ts`; one ignored probe in
  `app/src-tauri/tests/e2e_agent.rs`
- Changelog: `changelog.d/streaming-replies.fixed.md`

## Behaviour

- Replies stream as they are written: text and thinking grow live, block after block, and nothing
  shown earlier disappears when a block completes.
- The sidecar merges the per-block messages of one id into one growing list of blocks.
- Text reaches the UI at most once per block every 50 ms, and always before any later event.
- A subagent's stream never writes into the main reply.
- While thinking streams and its disclosure is closed, a muted one-line preview of the newest
  thinking shows beside the toggle; it goes away when the reply's message completes.

## Interfaces

Produces (sidecar `protocol.ts`; `app/ui/src/agent-types.ts` mirrors it exactly):

```ts
| { kind: "textDelta"; messageId: string; text: string; index?: number; thinking?: true }
| { kind: "assistantMessage"; messageId: string; blocks: Block[]; nextIndex?: number }
```

- `index`: the stream's content block index (`event.index`), when it is a number.
- `thinking: true` only for thinking text; text deltas leave the field out.
- `nextIndex`: how many raw content blocks the agent has delivered for this id so far, counting
  blocks Peroun does not show (for example redacted thinking).

`sidecar/src/claude/deltas.ts`:

```ts
export const DELTA_FLUSH_MS = 50;
export type DeltaBuffer = { push(e: AgentEvent): void; flush(): void };
export function createDeltaBuffer(emit: (e: AgentEvent) => void, flushMs?: number): DeltaBuffer;
```

`app/ui/src/chat/preview.ts`:

```ts
export const PREVIEW_CHARS = 120;
export function thinkingPreview(text: string): string;
```

`app/ui/src/chat/reducer.ts`: the `assistant` chat item gains `nextIndex?: number` and
`deltaIndex?: number`. `createMapState()`, `mapMessage()` and `reduce()` keep their signatures.

## Rulings

1. **Stream events** (`type: "stream_event"`): a frame whose `parent_tool_use_id` is a non-empty
   string maps to nothing, and its `message_start` does not change the current message id.
   `content_block_delta` with `delta.type` `text_delta` maps to a `textDelta` with
   `text: delta.text`; with `thinking_delta` to a `textDelta` with `text: delta.thinking` and
   `thinking: true`. Both carry `index` when `event.index` is a number. Other deltas
   (`signature_delta`, `input_json_delta` and so on) and other stream events map to nothing.
2. **Merge by id.** The map state holds, per message id, the raw blocks delivered so far as
   `{ type, key }` (key: the text for `text`, the thinking for `thinking`, the id for `tool_use`,
   `""` otherwise). For an incoming assistant message with raw blocks R: if R and the held list agree
   on every position both have (same type and key), the held list becomes the longer of the two;
   otherwise R is appended. The event carries the held list's mapped blocks (text, thinking,
   tool use, in order) and `nextIndex` = the held list's length. A `result` message clears all held
   lists. Subagent assistant messages merge the same way under their own ids.
3. **Coalescing.** `push` holds a `textDelta` while the next one has the same `messageId`, `index`
   and `thinking`, joining their text. Any other event (including a delta with another key) first
   emits what is held, then itself. What is held is emitted `flushMs` after the first held delta.
   `flush()` emits what is held. Every event the Claude backend emits for a session, including
   `models`, `commands`, `error` and `closed`, goes through that session's buffer.
4. **Reducer, `textDelta`.** With no assistant item for the id, create one (`streaming: true`; the
   text goes to `thinking` when `thinking` is set, else to `text`; `deltaIndex: index`). With an
   item that is not streaming, accept the delta only when both `index` and the item's `nextIndex`
   are numbers and `index >= nextIndex`; otherwise ignore it (the 0.4.0 rule, which the existing
   test `late_delta_after_final_is_ignored` keeps). An accepted delta appends to its field; when
   that field is not empty and `index` is a number different from `deltaIndex`, `"\n\n"` goes
   first. It sets `streaming: true` and `deltaIndex: index`.
5. **Reducer, `assistantMessage`.** As in 0.4.0 (replace the item, tool cards after it), plus
   `nextIndex: action.nextIndex`. **`turnEnd` and `closed`** also set `streaming: false` on every
   assistant item.
6. **Preview.** `thinkingPreview(text)` collapses each run of whitespace to one space and trims;
   when the result is longer than `PREVIEW_CHARS` it is `"…"` plus its last `PREVIEW_CHARS`
   characters. The thinking toggle keeps its accessible name "Thinking". While the item is streaming,
   has thinking and the disclosure is closed, the toggle is followed by
   `<span class="thinking-preview" aria-hidden="true">` with the preview and a
   `<span class="thinking-live" aria-hidden="true">` dot. Neither shows when not streaming or open.
7. **CSS** (`stream.css`): the preview is one line (`white-space: nowrap`, `overflow: hidden`,
   `text-overflow: ellipsis`) in `var(--muted-fg)`; the dot pulses only inside
   `@media (prefers-reduced-motion: no-preference)`. Only `var(--…)` colours.
8. No change to the Rust host: its history already drops a message's `textDelta` entries when that
   message's `assistantMessage` arrives, and thinking deltas are `textDelta` events.

## Tests

Sidecar, `stream-merge.test.ts` (synthetic SDK frames through `createMapState()` and
`mapMessage()`):

- `per_block_messages_merge_by_id`: assistant `m1` with `[thinking "plan"]`, then assistant `m1` with
  `[text "Hello"]`; the second maps to `assistantMessage` `m1` with blocks thinking "plan", text
  "Hello" and `nextIndex` 2.
- `four_block_reply_keeps_every_block_in_order`: four `m1` messages (thinking, text "A", tool use
  `t1`, text "B"); the last event's blocks are those four in that order, `nextIndex` 4.
- `repeated_message_is_not_duplicated`: the same one-block message twice gives one block; a
  two-block message `[thinking, text]` after `[thinking]` gives two blocks, not three.
- `result_forgets_held_blocks`: after a `result`, an `m1` message with `[text "new"]` maps to blocks
  `[text "new"]` only.
- `thinking_deltas_are_mapped`: after `message_start` `m1`, a `thinking_delta` at index 0 maps to
  `{ kind: "textDelta", messageId: "m1", text, index: 0, thinking: true }`; a `text_delta` at index
  1 to the same shape without `thinking`; `signature_delta` and `input_json_delta` map to `[]`.
- `subagent_stream_events_stay_out_of_the_reply`: `message_start` `m1`, then frames with
  `parent_tool_use_id: "tool-9"` (`message_start` `m9`, a text delta "sub") map to `[]`; a following
  main text delta maps with `messageId: "m1"`.

Sidecar, `stream-deltas.test.ts` (fake timers):

- `deltas_coalesce_within_50ms`: three deltas for `m1`/index 0 within 10 ms emit nothing; at 50 ms one
  `textDelta` with the joined text.
- `pending_delta_flushes_before_any_other_event`: a held delta then an `assistantMessage` emit, at
  once and in that order, the delta and the message.
- `different_block_or_kind_splits`: deltas for index 0, then index 1, then a thinking delta at index
  1 come out as three events in order.
- `flush_emits_what_is_held`: a held delta comes out on `flush()` with no timer advance.
- `closed_flushes_pending_deltas`: through `createClaudeBackend` with a fake query that yields a
  `message_start`, a text delta and then ends, the emitted events hold the `textDelta` before
  `closed`.

UI, `reducer-stream.test.ts`:

- `later_block_delta_after_a_finished_block_streams`: `assistantMessage` `m1` `[text "A"]`
  `nextIndex: 1`, then `textDelta` `m1` "B" index 1; the item's text is "A\n\nB", `streaming` true.
- `late_delta_for_a_finished_block_is_ignored`: after `nextIndex: 2`, a delta with index 1, and one
  with no index, leave the item unchanged.
- `new_block_starts_a_new_paragraph`: deltas "A" index 0 then "B" index 2 give "A\n\nB"; "A" then
  "B" both at index 0 give "AB".
- `thinking_delta_goes_to_thinking`: a thinking delta fills `thinking`, not `text`.
- `turn_end_ends_streaming`: after deltas, `turnEnd` leaves every assistant item `streaming: false`.
- `thinking_preview_shapes_text`: `thinkingPreview("a \n\n b")` is "a b"; 300 characters give "…"
  plus the last 120.

UI, `stream-view.test.tsx` (`ChatView` with pushed events, as in the existing chat tests):

- `four_block_reply_keeps_every_block_in_order`: push the mapped events of a thinking, text "Alpha",
  tool `t1`, text "Omega" reply with deltas in between; after each push every text shown before is
  still in the document; at the end "Alpha" and "Omega" are shown and one tool card for `t1` follows
  the reply.
- `thinking_preview_while_streaming`: thinking deltas show the preview text (with
  `aria-hidden="true"`) next to a collapsed "Thinking" toggle; opening the toggle hides the preview
  and shows the full thinking; the `assistantMessage` removes the preview.

UI, `stream-css.test.ts`: `stream.css` uses no hex colour; its animation sits inside
`prefers-reduced-motion: no-preference`.

End to end, `replies_stream_before_they_complete` (ignored; spends a few tokens): a prompt such as
"Write the numbers one to thirty as words, one per line." yields, for one message id, at least two
`textDelta` events before the first `assistantMessage` of that id that holds text.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- tests/stream-merge.test.ts
  tests/stream-deltas.test.ts` and `npm run --workspace app/ui test:run -- tests/streaming`; they
  fail (no `deltas.ts` or `preview.ts`, unmapped thinking, dropped deltas). Commit
  `test(P2-T40): …`.
- [ ] Implement rulings 1–3 in `map.ts`, `deltas.ts` and `backend.ts`; 4–5 in `reducer.ts`; 6–7 in
  `preview.ts`, `MessageList.tsx` and `stream.css`.
- [ ] Run the two commands again; they pass, and so do the existing chat and sidecar suites.
- [ ] `cargo xtask check` passes.
- [ ] Add the changelog fragment ("Replies stream as they are written again, thinking included.")
  and commit `feat(P2-T40): …`.
