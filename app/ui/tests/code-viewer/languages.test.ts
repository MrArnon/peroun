import { expect, test } from "vitest";
import { languageFor, languageName } from "../../src/viewer/tokens/languages";

test("language_from_name_extension_and_shebang", () => {
  expect(languageFor("ts")).toBe("typescript");
  expect(languageFor("tsx")).toBe("tsx");
  expect(languageFor("dockerfile")).toBe("docker");
  expect(languageFor("makefile")).toBeNull();
  expect(languageFor("typescript")).toBe("typescript");
  expect(languageFor(null, "#!/usr/bin/env python3")).toBe("python");
  expect(languageFor("gitignore")).toBeNull();
  expect(languageName("csharp")).toBe("C#");

  expect(languageFor("mjs")).toBe("javascript");
  expect(languageFor("pyi")).toBe("python");
  expect(languageFor("yml")).toBe("yaml");
  expect(languageFor("zsh")).toBe("bash");
  expect(languageFor("shell")).toBe("bash");
  expect(languageFor("csproj")).toBe("markup");
  expect(languageFor("kts")).toBe("kotlin");
  expect(languageFor(null, "#!/bin/sh")).toBe("bash");
  expect(languageFor(null, "#!/usr/bin/env node")).toBe("javascript");
  expect(languageFor(null, "no shebang here")).toBeNull();
  expect(languageFor(null)).toBeNull();
  expect(languageName("typescript")).toBe("TypeScript");
  expect(languageName("bash")).toBe("Shell");
  expect(languageName("markup")).toBe("HTML and XML");
  expect(languageName(null)).toBeNull();
});
