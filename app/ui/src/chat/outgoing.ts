import type { Attachment } from "../agent-types";

export type OutgoingMessage = { text: string; attachments: Attachment[] };
