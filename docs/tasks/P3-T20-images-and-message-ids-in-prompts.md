---
id: P3-T20
title: "Images and message ids in prompts"
plan: plan-3c-composer-and-sessions
status: done
depends_on: [P3-T19]
test_commit: cba1814479f881f0acfc9f0da8f38f4d24308a06
feat_commit: e228b9dd9cb885fe96100e2d2a2e6e8ffa462103
---

# P3-T20: Images and message ids in prompts

Lane A, first. The sidecar accepts a message id and images with a prompt and sends them to the
agent as one user message.

## Files

- Modify: `sidecar/src/server.ts`, `sidecar/src/claude/backend.ts`, `sidecar/src/mock-backend.ts`
- Create: `sidecar/src/claude/content.ts`
- Tests: `sidecar/tests/prompt-content.test.ts`
- Changelog: none (P3-T28 describes the feature)

## Shapes

From P3-S2 K1 and K2 (`docs/spikes/s5-composer-probe.md`), the shape below is what the agent takes:

- Image blocks first, then the text block, in one user message with `uuid` beside `message`. The
  agent keeps that order and adds text blocks of its own (a reminder before a session's first
  prompt, a note naming its copy of each image), which the sidecar never builds.
- The agent re-encodes large images itself and drops one it cannot decode, so the sidecar passes
  the data unchanged and checks only form and size.
- The agent checks no id and silently drops a message whose `uuid` it has already seen; the
  sidecar checks the form here, and the core refuses a reuse (P3-T23).

## Behaviour

- `session/prompt` takes `{ sessionKey, text, uuid?, images? }`.
  - `uuid`, when present, must match `^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$`
    (a canonical lowercase version 4 UUID); else `INVALID_PARAMS` "uuid is not a message id".
  - `images`, when present, is a list of at most 10 `{ mediaType, data }` with `mediaType` in
    `IMAGE_MEDIA_TYPES` and `data` a non-empty base64 string (`[A-Za-z0-9+/]` with `=` padding,
    length a multiple of 4) of at most 7,000,000 characters; else `INVALID_PARAMS` "images are not
    valid". The sidecar does not decode or sniff; the core already has.
  - The answer is `{}` as today.
- The agent backend (`claude/backend.ts`) pushes one user message:
  `{ type: "user", message: { role: "user", content }, parent_tool_use_id: null, origin: { kind:
  "human" }, uuid? }` where `content` is the plain `text` when there are no images (today's shape,
  unchanged), else the image blocks in order, then `{ type: "text", text }` (left out when `text`
  is empty, so a message may be images alone):
  `{ type: "image", source: { type: "base64", media_type, data } }`. `uuid` is set only when given.
- The mock backend's `MockSession` gains `extras: ({ uuid?: string; images?: PromptImage[] } |
  undefined)[]`, one entry per prompt beside `prompts`.

## Interfaces

```ts
// sidecar/src/claude/content.ts
export const MAX_PROMPT_IMAGES = 10;
export const MAX_IMAGE_DATA_CHARS = 7_000_000;
export function isMessageId(v: unknown): v is string;
export function parseImages(v: unknown): PromptImage[];          // throws Error on bad input
export function userContent(text: string, images: PromptImage[]): string | unknown[];
```

`server.ts` turns a thrown `parseImages` error into `INVALID_PARAMS` with the message above.

## Tests

`sidecar/tests/prompt-content.test.ts`, through `createServer` and `createClaudeBackend` with a
fake query that records what the prompt iterable yields (as `mcp-live.test.ts` does):

- `text_only_prompt_keeps_its_shape`: `{ text: "hi" }` → one message with `content: "hi"`, no
  `uuid` key.
- `uuid_is_passed_on`: a valid id → the message's `uuid` equals it.
- `bad_uuid_is_refused`: `"ABC"`, an upper-case UUID, a version 1 UUID and `42` → `-32602` with
  "uuid is not a message id"; nothing pushed.
- `images_become_blocks_before_text`: two images (png, jpeg) and text → content is
  `[image png, image jpeg, text]` with `source.type: "base64"` and the data unchanged.
- `bad_images_are_refused`: 11 images; `image/svg+xml`; empty data; data with a space; data of
  7,000,004 characters; `images: "x"` → `-32602` "images are not valid"; nothing pushed.
- `user_content_helper`: `userContent("t", [])` is `"t"`; with one image, an array of two blocks;
  `userContent("", [img])` is one image block.
- `mock_backend_records_extra`: after a prompt with a uuid and one image, the mock session's
  `extras[0]` holds that uuid and one image; after a text-only prompt, `undefined`.

## Steps

- [ ] Write the tests above in a sparse worktree without implementation sources.
- [ ] Run `npm run --workspace sidecar test:run -- prompt-content`; they fail. Commit
  `test(P3-T20): …`.
- [ ] `content.ts`; params in `server.ts`; the backend's prompt; the mock backend.
- [ ] The tests pass; `npm run --workspace sidecar typecheck`; `cargo xtask check --fast`.
- [ ] `feat(P3-T20): …`.
