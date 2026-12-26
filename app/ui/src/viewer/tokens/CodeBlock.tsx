import { Fragment, useEffect, useState } from "react";
import { visibleText } from "../../changes/visible";
import "./tokens.css";
import { type Token, tokenize } from "./tokenize";

const BLOCK_MAX_LINES = 2_000;

export function TokenRuns({ tokens }: { tokens: Token[] }) {
  let at = 0;
  const runs = tokens.map((token) => {
    const key = at;
    at += token.text.length;
    return token.type ? (
      <span key={key} className={`tok tok-${token.type}`}>
        {visibleText(token.text)}
      </span>
    ) : (
      <Fragment key={key}>{visibleText(token.text)}</Fragment>
    );
  });
  return <>{runs}</>;
}

export function CodeBlock({ text, language }: { text: string; language: string | null }) {
  const [tokens, setTokens] = useState<{ text: string; lines: Token[][] } | null>(null);

  useEffect(() => {
    if (!language) return;
    let live = true;
    const head = text.split("\n").slice(0, BLOCK_MAX_LINES).join("\n");
    tokenize(head, language).then((lines) => {
      if (live) setTokens({ text, lines });
    });
    return () => {
      live = false;
    };
  }, [text, language]);

  const lines = tokens?.text === text ? tokens.lines : [];
  let at = 0;
  return (
    <pre className="code-block">
      <code>
        {text.split("\n").map((row, i) => {
          const key = at;
          at += row.length + 1;
          return (
            <Fragment key={key}>
              {i > 0 ? "\n" : null}
              {lines[i] ? <TokenRuns tokens={lines[i]} /> : visibleText(row)}
            </Fragment>
          );
        })}
      </code>
    </pre>
  );
}
