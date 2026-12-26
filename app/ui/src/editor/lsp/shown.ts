// Hidden and bidirectional characters from a server or a path show as marks, as in the viewer.
// Kept free of imports so the glue's chunk holds it whole.
const HIDDEN = /(?![\t\n])[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}]/gu;

const mark = (c: string) =>
  `<U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}>`;

export const shown = (text: string) => text.replace(/\r\n/g, "\n").replace(HIDDEN, mark);
