# S17 fixtures (synthetic)

Shapes of what each program printed in the 1.3.1 probe (spike S17), with fake values: every
code is `FAKE-…`, every address is on `example.test`, the key is `sk-FAKE-…`, and brand words
in the programs' own lines are left out. Only the lines a parser needs are kept.

| File | Program and command | Exit |
| --- | --- | --- |
| `codex-login-status-signed-out.txt` | `codex login status`, signed out | 1 |
| `codex-login-status-api-key.txt` | `codex login status`, a fake key stored | 0 |
| `codex-device-auth-start.txt` | `codex login --device-auth`, first 20 s | runs until stopped |
| `codex-logout-signed-out.txt` | `codex logout` | 0 |
| `kimi-login-start.txt` | `kimi login`, first 20 s | runs until stopped |
| `kimi-provider-list-signed-out.txt` | `kimi provider list`, signed out | 0 |
| `kimi-acp-auth-methods.json` | `kimi acp`, `initialize` answer's `authMethods` | — |
| `copilot-device-code-start.txt` | `copilot login --device-code`, first 20 s | runs until stopped |
| `opencode-auth-list-empty.txt` | `opencode auth list`, nothing stored | 0 |
| `vibe-logout-signed-out.txt` | `vibe logout`, signed out | 0 |
