import "./prismSetup";
import Prism from "prismjs";
import "prismjs/components/prism-typescript.js";
import "prismjs/components/prism-jsx.js";
import "prismjs/components/prism-tsx.js";
import "prismjs/components/prism-python.js";
import "prismjs/components/prism-rust.js";
import "prismjs/components/prism-csharp.js";
import "prismjs/components/prism-java.js";
import "prismjs/components/prism-go.js";
import "prismjs/components/prism-c.js";
import "prismjs/components/prism-cpp.js";
import "prismjs/components/prism-sql.js";
import "prismjs/components/prism-bash.js";
import "prismjs/components/prism-powershell.js";
import "prismjs/components/prism-json.js";
import "prismjs/components/prism-yaml.js";
import "prismjs/components/prism-toml.js";
import "prismjs/components/prism-markdown.js";
import "prismjs/components/prism-scss.js";
import "prismjs/components/prism-docker.js";
import "prismjs/components/prism-ini.js";
import "prismjs/components/prism-diff.js";
import "prismjs/components/prism-kotlin.js";
import "prismjs/components/prism-swift.js";
import "prismjs/components/prism-ruby.js";
import "prismjs/components/prism-markup-templating.js";
import "prismjs/components/prism-php.js";
import { flatten } from "./flatten";

type Request = { id: number; text: string; language: string };

const scope = self as unknown as {
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(message: unknown): void;
};

scope.onmessage = ({ data }) => {
  if (typeof data?.text !== "string" || typeof data.language !== "string") return;
  const { languages } = Prism;
  const grammar = Object.hasOwn(languages, data.language) ? languages[data.language] : null;
  let lines = null;
  try {
    if (grammar && typeof grammar === "object") lines = flatten(Prism.tokenize(data.text, grammar));
  } catch {
    lines = null;
  }
  scope.postMessage({ id: data.id, lines });
};
