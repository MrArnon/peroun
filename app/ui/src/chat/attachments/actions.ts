import type { Attachment } from "../../agent-types";
import { attachmentAddImage, attachmentRemove } from "../../api";
import { clearCount, MAX_ATTACHMENTS, pendingAttachments, setPendingAttachments } from "./pending";
import { readAsBase64 } from "./readImage";

type Say = (status: string) => void;

const TOO_MANY = "Up to 10 attachments a message.";
const TOO_LARGE = "Images up to 5 MB.";
const REFUSALS = new Set([
  TOO_LARGE,
  "Images up to 8000 pixels a side.",
  "PNG, JPEG, GIF or WebP only.",
  TOO_MANY,
  "Too many attachments are waiting in this session.",
  "This file name cannot be attached.",
  "Drop the files again.",
  "The file is no longer there.",
  "An attachment is no longer available.",
]);

// The core decides; this only spares reading and sending a file it would refuse anyway.
const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

export async function add(
  key: string,
  load: Promise<Attachment | Attachment[]>,
  say: Say,
  since = clearCount(key),
) {
  try {
    const got = ([] as Attachment[]).concat(await load);
    const now = pendingAttachments(key);
    // Sent or closed meanwhile: what came back belongs to no message.
    const room = clearCount(key) === since ? Math.max(0, MAX_ATTACHMENTS - now.length) : 0;
    if (room) setPendingAttachments(key, [...now, ...got.slice(0, room)]);
    for (const a of got.slice(room)) attachmentRemove(key, a.id).catch(() => {});
    if (clearCount(key) === since) say(got.length > room ? TOO_MANY : "");
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    say(REFUSALS.has(msg) ? msg : "Could not attach that.");
  }
}

// Each file's answer comes back on its own; the first refusal is the one shown.
export async function paste(key: string, files: File[], say: Say) {
  const said: string[] = [];
  await Promise.all(
    files.map((f, i) =>
      add(key, readImage(key, f), (s) => {
        said[i] = s;
      }),
    ),
  );
  say(said.find(Boolean) ?? "");
}

async function readImage(key: string, f: File) {
  if (f.type.startsWith("image/") && f.size > MAX_IMAGE_BYTES) throw new Error(TOO_LARGE);
  return attachmentAddImage(key, f.type, await readAsBase64(f), f.name);
}
