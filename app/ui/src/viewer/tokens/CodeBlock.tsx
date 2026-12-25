export function CodeBlock({ text }: { text: string; language: string | null }) {
  return <pre>{text}</pre>;
}
