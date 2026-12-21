# Values

When two reasonable options conflict, prefer the one that serves the earlier value.

1. **Never surprising about where data goes.** A session talks only to the provider its connection
   profile names. Simargl itself makes no network calls and collects no telemetry. Hooks and
   permission prompts the agent defines are never bypassed.
2. **License-clean.** Every line of code and every dependency can be shipped under Apache-2.0.
3. **Tests before code.** Behaviour is pinned by tests written from the task, not from the
   implementation.
4. **Fast.** Opening the app, switching sessions and searching feel instant. Measure it.
5. **Local-first.** Everything works offline except the agents' own calls to their providers.
6. **Works the same on macOS, Windows and Linux.**
7. **Small and replaceable parts.** Each crate and component has one job and a narrow interface,
   so an agent backend, viewer or language server can be swapped without touching the rest.
