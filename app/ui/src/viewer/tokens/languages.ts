// grammar:display name:the names, extensions and fence words that pick it
const TABLE = `typescript:TypeScript:ts mts cts
tsx:TSX:
javascript:JavaScript:js mjs cjs node
jsx:JSX:
python:Python:py pyi python3 py3
rust:Rust:rs
csharp:C#:cs c# dotnet
java:Java:
go:Go:golang
c:C:h
cpp:C++:cc cxx hpp hh c++
sql:SQL:
bash:Shell:sh zsh ksh shell console shellsession
powershell:PowerShell:ps1 psm1 pwsh ps
json:JSON:jsonc
yaml:YAML:yml
toml:TOML:
markdown:Markdown:md
markup:HTML and XML:html htm xhtml xml svg plist csproj props targets xaml
css:CSS:
scss:SCSS:
docker:Dockerfile:dockerfile
ini:INI:cfg conf editorconfig
diff:Diff:patch
kotlin:Kotlin:kt kts
swift:Swift:
ruby:Ruby:rb
php:PHP:`;

const NAMES = new Map<string, string>();
const BY_HINT = new Map<string, string>();
for (const row of TABLE.split("\n")) {
  const [grammar, name, words] = row.split(":");
  NAMES.set(grammar, name);
  BY_HINT.set(grammar, grammar);
  for (const word of words.split(" ")) if (word) BY_HINT.set(word, grammar);
}

const INTERPRETERS: Record<string, string> = {
  python: "python",
  bash: "bash",
  sh: "bash",
  zsh: "bash",
  node: "javascript",
  ruby: "ruby",
  php: "php",
  pwsh: "powershell",
};

export const hasGrammar = (language: string) => NAMES.has(language);

function fromShebang(line: string | undefined): string | null {
  const words =
    line
      ?.match(/^#!\s*(.*)/)?.[1]
      .trim()
      .split(/\s+/) ?? [];
  let program = words.shift()?.split("/").pop();
  if (program === "env") program = words.find((w) => !w.startsWith("-"));
  const bare = program?.replace(/[\d.]+$/, "");
  return (bare && INTERPRETERS[bare]) || null;
}

export function languageFor(hint: string | null, firstLine?: string): string | null {
  const key = hint?.toLowerCase().replace(/^\./, "");
  return (key && BY_HINT.get(key)) || fromShebang(firstLine);
}

export function languageName(language: string | null): string | null {
  return (language && NAMES.get(language)) || null;
}
