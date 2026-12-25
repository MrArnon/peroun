// A syntax class, or null for plain text.
export type Token = { text: string; type: string | null };

export async function tokenize(text: string, _language: string | null): Promise<Token[][]> {
  return text.split("\n").map((line) => [{ text: line.replace(/\r/g, ""), type: null }]);
}
