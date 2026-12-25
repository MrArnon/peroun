import { GlyphSvg } from "../glyphs";

export { AttachmentChips } from "./AttachmentChips";
export { add, paste } from "./actions";
export { listenDrop } from "./listenDrop";

export const Paperclip = () => (
  <GlyphSvg>
    <path d="M13 7.5 8 12.5a3 3 0 0 1-4.5-4.2L9 2.8a2 2 0 0 1 2.9 2.8L6.6 11a1 1 0 0 1-1.5-1.4L10 4.8" />
  </GlyphSvg>
);
