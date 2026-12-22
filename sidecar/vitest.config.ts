import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["tests/**/*.test.ts"],
    coverage: {
      provider: "v8",
      include: ["src/**/*.ts"],
      // The entry point only wires stdio to the server; backend.ts holds interfaces only.
      exclude: ["src/main.ts", "src/backend.ts"],
      reporter: ["text-summary"],
      thresholds: { lines: 80 },
    },
  },
});
