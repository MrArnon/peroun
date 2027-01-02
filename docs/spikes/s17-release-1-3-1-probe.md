# Spike S17: the 1.3.1 probe (P14-S1)

- Date: 2027-01-02. Host: macOS, arm64, Node.js 26 (Homebrew). Linux: a probe image built
  on the gate's image `peroun-linux` (Debian 12, Node.js 24.24.0, arm64) with `dbus`,
  `gnome-keyring`, `libsecret-tools` added. Tree: `lane/p14-s1` at e41ed119.
- Rulings in force: P14 R1 to R4 (the owner approved the installs), P13 R5 and R18.
- Scratch, outside the repository: `/tmp/peroun-p14-probe/` (`scripts/` the image, the run
  harness and the `initialize` client; `out/` one log per row, mode and system; `mac/` the host
  prefix and its runs). The container runner here shares no `/tmp` folder, so scripts went in
  with `docker cp` and results came out on standard output; nothing was mounted.
- Fixtures (synthetic): `docs/spikes/s17-fixtures/`.
- Limits kept: every run had a fresh HOME, XDG folders and an empty account folder; no
  `DISPLAY`; `BROWSER` and `xdg-open`, `open`, `gio` and the other openers on PATH were
  recording programs that exit 1; no sign-in was completed, no code typed, no prompt sent. The
  owner's home, config, keychain and accounts were never touched (on macOS a sandbox denied
  them, below). No Peroun binary ran.

## 1. Installs

Each program went into its own prefix: on Linux `/opt/p/<package>` inside the image
(`npm install --prefix`; `uv tool install` with its own tool, bin, Python and cache folders),
on macOS `/tmp/peroun-p14-probe/mac/p/<package>` with a throwaway npm cache and home. Nothing
needed an account to install or start.

| Row | Package (install) | Version | Licence (package metadata) | Notes |
| --- | --- | --- | --- | --- |
| `codex-acp` | `@agentclientprotocol/codex-acp` (npm) | 2.18.0 | Apache-2.0 | no sign-in subcommands of its own; sign-in, status and sign-out come from `codex` |
| (companion) | `@openai/codex` (npm), program `codex` | 0.180.0 | Apache-2.0 | same folder variable, same credential file |
| `gemini` | `@google/gemini-cli` (npm) | 0.74.1 | Apache-2.0 | |
| `copilot` | `@github/copilot` (npm) | 1.0.129 | "SEE LICENSE IN LICENSE.md" (proprietary, as the row says) | unpacks itself into the user cache on first run |
| `opencode` | `opencode-ai` (npm, a per-platform binary package) | 1.19.6 | MIT | |
| `qwen` | `@qwen-code/qwen-code` (npm) | 0.36.1 | none in the npm metadata; the repository says Apache-2.0 | |
| `vibe-acp` | `mistral-vibe` (PyPI, `uv tool install`), programs `vibe` and `vibe-acp` | 3.2.10 | Apache-2.0 | `uv` fetched its own Python 3.12 |
| `kimi` | `@moonshot-ai/kimi-code` (npm) | 2.12.0 | MIT | |

macOS installs: only the rows with a file-storage forcing (R4): `codex-acp` with `codex`,
`gemini`, `copilot`, `qwen`. `opencode`, `vibe-acp` and `kimi` have none and did not run there.

## 2. Method

Linux, per row, three modes in a fresh container each (`docker create --init`, then `start`):
`plain` (no credential store), `keyring` (`dbus-run-session` with `gnome-keyring-daemon
--unlock --components=secrets`, a fake password) and `forced` (the keyring plus the row's
forcing). In each: a stamp; `--version`; the status command; for `codex` a fake key stored
(`printf sk-FAKE-… | codex login --with-api-key`, a local write, no account) and the status
again; the sign-in start in a pty (`script -qfc`, 20 s, then SIGINT); `initialize` over stdio
to the row's ACP mode (the `s8` client: `protocolVersion: 1`, `clientCapabilities: {}`, every
agent request answered "method not found", no `session/new`); the sign-out command; the status
again. After each step: the folder's tree and, with the keyring, every Secret Service item
(`secretstorage` listing all collections, equal to `secret-tool search --all` with no filter).
At the end: every file and folder newer than the stamp anywhere (`find / -xdev -newer`, without
`/proc`, `/sys`, `/dev`, the folder, `/tmp`), and the opener calls.

macOS, per forcing row, one run under `sandbox-exec` from `env -i` with an allowlist: the
security server (`com.apple.SecurityServer`, `securityd`, `secd`, the security agent) denied,
`/usr/bin/open` and `/usr/bin/security` denied, every read and write under the owner's home
denied; HOME, XDG folders, TMPDIR and the folder under `mac/runs/<row>`; the forcing set. Files:
`find -newer` over the run folder, names only under `/private/tmp`, and names only, newer than
the stamp and matching agent names, in six `~/Library` folders; the count of entries newer than
the stamp in `~/Library/Keychains` (0 in every run).

## 3. The five rules per row (spec A1)

"Folder only" means no file outside the folder was new after the stamp, apart from the named
caches. Keyring items were 0 before and after every step of every `keyring` and `forced` run,
on every row, so rule 5's line says what else was seen.

### `codex-acp` (with `codex`): passes on Linux; not on macOS

| Rule | Linux (plain, keyring, forced) | macOS (forced, sandboxed) |
| --- | --- | --- |
| 1 folder | `CODEX_HOME`: every write in the folder (`auth.json` 0600, `log/`, `tmp/arg0-*`; the ACP mode adds `skills/`, `*.sqlite`, `installation_id`, `.tmp/`). Outside: none (`/var/tmp`'s time changed, no file left) | the same, in the folder only |
| 2 status | `codex login status`: signed out exit 1, "Not logged in"; with the fake key exit 0, "API key configured - sk-FAKE-***-0000" | the same |
| 3 sign-in | `codex login --device-auth` prints an address and a one-time code, then waits; no opener call | not observed: the request failed ("error sending request"), the program's TLS needs the security server the sandbox denies |
| 4 sign-out | `codex logout` exit 0 removes `auth.json` (locks stay); status then exit 1 | the same |
| 5 store | the fake key went to `auth.json` in all three modes; the default store is the file; no item | forcing `cli_auth_credentials_store = "file"` in the folder's `config.toml`; keychain denied, nothing in `~/Library/Keychains` |

ACP `authenticate` methods: `api-key` and `chat-gpt` (the vendor's account, a browser flow).
Starting `codex login --device-auth` removed the stored `auth.json` at once, before any
approval: a started and stopped sign-in leaves the connection signed out.

### `kimi`: rules 1, 3, 4, 5 pass on Linux; rule 2 only signed out; not run on macOS

| Rule | Linux (plain, keyring) |
| --- | --- |
| 1 folder | `KIMI_CODE_HOME`: `config.toml`, `device_id`, `experimental-migrations.json`, `telemetry/` (all 0600/0700). Outside: Node's compile cache `$HOME/.cache/kimi-code/compile/…` (no account data) |
| 2 status | `kimi provider list` exit 0, "No providers configured." signed out; `kimi doctor` checks only config files. The signed-in answer and the credential file need a completed sign-in: not observed |
| 3 sign-in | `kimi login` prints "Opening browser for … device login: <address>?user_code=<code>", the code again, "Code expires in 1800s.", then waits; it calls `xdg-open <address>`, not `BROWSER` |
| 4 sign-out | no sign-out command (`kimi logout` prints the main help); the folder's removal |
| 5 store | no item; no file outside the folder |

ACP `authenticate` methods: one, `login`, `type: "terminal"`, with `args: ["--login"]`, `env`
naming `KIMI_CODE_HOME` and `_meta.terminal-auth` (`command` the program's path, `args`
`["login"]`). Fixture `kimi-acp-auth-methods.json`.

### `gemini`: fails rules 2 and 3

| Rule | Linux (plain, keyring, forced) | macOS (forced, sandboxed) |
| --- | --- | --- |
| 1 folder | `GEMINI_CLI_HOME`: everything under `$GEMINI_CLI_HOME/.gemini` (`projects.json`, `state.json`, `installation_id`, `history/`, `tmp/`); outside: none | the same |
| 2 status | no status command; no credential file exists before a completed sign-in, so a file probe is not observable | the same |
| 3 sign-in | the terminal UI started without a sign-in prompt in 20 s with no input; no sign-in subcommand | the same |
| 4 sign-out | no command outside the terminal UI; the folder's removal | — |
| 5 store | `GEMINI_FORCE_FILE_STORAGE=true` changed nothing observable before a sign-in; no item | keychain denied, nothing in `~/Library/Keychains` |

ACP methods: `oauth-personal` (the vendor's account), `gemini-api-key`, `vertex-ai`, `gateway`.

### `copilot`: fails rules 1, 2 and 4

| Rule | Linux (plain, keyring, forced) | macOS (forced, sandboxed) |
| --- | --- | --- |
| 1 folder | `COPILOT_HOME`: `logs/`, `config.json`, `settings.json.lock`. Outside: a device id `$HOME/.cache/Microsoft/DeveloperTools/deviceid` and its own unpacked program under `$HOME/.cache/copilot/pkg/` | the same under `$HOME/Library/Application Support/…` and `$HOME/Library/Caches/copilot/` |
| 2 status | no status command (`copilot config list` is refused, exit 1) | the same |
| 3 sign-in | `copilot login --device-code` prints "To authenticate, visit <address> and enter code <code>", then waits; it also calls both `BROWSER` and `xdg-open` with the address | not observed: "no trust roots available for TLS" under the sandbox |
| 4 sign-out | no command outside the terminal UI | — |
| 5 store | `storeTokenPlaintext: true` in the folder's `config.json`; the token's place needs a completed sign-in | keychain denied |

ACP method: `copilot-login`, "Run `copilot login` in the terminal".

### `opencode`: fails rule 1 (Linux only)

| Rule | Linux (plain, keyring) |
| --- | --- |
| 1 folder | no folder variable: `opencode auth list` names `~/.local/share/opencode/auth.json` (XDG data). The program's own variable names (read from its binary) move the configuration (`OPENCODE_CONFIG_DIR`) or the database (`OPENCODE_DB`), never the credentials; `OPENCODE_TEST_HOME` is a test hook. Outside the home: it fills the npm cache at run time |
| 2 status | `opencode auth list` exit 0, "0 credentials" |
| 3 sign-in | `opencode auth login` opens a provider picker ("Add credential") that needs input |
| 4 sign-out | `opencode auth logout` exit 0, "No credentials found" |
| 5 store | a file; no item |

ACP method: one, "Login with opencode", "Run `opencode auth login` in the terminal".

### `qwen`: fails rules 2 and 3

| Rule | Linux (plain, keyring, forced) | macOS (forced, sandboxed) |
| --- | --- | --- |
| 1 folder | `QWEN_HOME`: nothing written in the folder before a sign-in. Outside: the npm cache and log (`~/.npm` on macOS, with `_update-notifier-last-checked`) | the same |
| 2 status | no status command; `qwen auth` says "(removed)" | the same |
| 3 sign-in | the terminal UI opens a "Connect a Provider" menu (an account with subscription, two key kinds, third-party and custom providers) that needs input; no sign-in subcommand | the same menu |
| 4 sign-out | no command outside the terminal UI; the folder's removal | — |
| 5 store | `QWEN_CODE_FORCE_FILE_STORAGE=true` changed nothing observable; no item | keychain denied |

ACP method: one, `openai`, "Requires setting the `OPENAI_API_KEY` environment variable" (no
account sign-in over ACP).

### `vibe-acp`: fails rules 2 and 3 (Linux only)

| Rule | Linux (plain, keyring) |
| --- | --- |
| 1 folder | `VIBE_HOME`: `trusted_folders.toml`, `logs/`, `vibehistory`. Outside: only Python bytecode caches in the `uv` Python |
| 2 status | no status command (`vibe config` only prints its help, exit 1). `vibe logout` answers "You are already signed out." exit 0, but it is a sign-out, not a status |
| 3 sign-in | `vibe-acp --setup` printed no readable text in 20 s |
| 4 sign-out | `vibe logout` exit 0 |
| 5 store | Python `keyring` by the docs; no forcing; no item before a sign-in |

ACP method: one, `browser-auth`, sign-in through the vendor's studio account (a browser flow).

## 4. Account specs

One row passes every rule on one system: `codex-acp` on Linux, with the status, sign-in and
sign-out run by its companion program `codex` (same folder, same `auth.json`). `kimi` passes
rules 1, 3, 4 and 5 on Linux; its rule 2 has only the signed-out side, so it is written here
as a candidate and does not pass until a signed-in marker is known.

```text
codex-acp (passes: Linux)
  home_var   CODEX_HOME
  program    codex            (not the row's program; see deviation 1)
  sign_in    ["login", "--device-auth"]
  status     Args(["login", "status"]): signed in when exit 0; signed out on exit 1 with
             "Not logged in"
  sign_out   Some(["logout"])
  clear_env  OPENAI_API_KEY, CODEX_API_KEY, CODEX_ACCESS_TOKEN, CODEX_CA_CERTIFICATE,
             SSL_CERT_FILE, CODEX_PATH, CODEX_CONFIG, MODEL_PROVIDER, DEFAULT_AUTH_REQUEST,
             INITIAL_AGENT_MODE, NO_BROWSER, APP_SERVER_LOGS
  fixed_env  none on Linux (the default store is the file); see deviation 2
  systems    [Linux]

kimi (candidate; rule 2 signed-in side not observed)
  home_var   KIMI_CODE_HOME
  sign_in    ["login"]
  status     Args(["provider", "list"]): signed out on "No providers configured."
  sign_out   None (the folder's removal)
  clear_env  KIMI_API_KEY, KIMI_BASE_URL, KIMI_CODE_BASE_URL, KIMI_CODE_OAUTH_HOST,
             KIMI_OAUTH_HOST, KIMI_CODE_CUSTOM_HEADERS, KIMI_CODE_REGION_MARKER, KIMI_MODEL_*,
             ANTHROPIC_API_KEY, ANTHROPIC_BASE_URL, OPENAI_API_KEY, OPENAI_BASE_URL,
             AWS_BEARER_TOKEN_BEDROCK, AWS_REGION, AWS_DEFAULT_REGION, AWS_PROFILE,
             AWS_BEDROCK_BASE_URL, GOOGLE_API_KEY, VERTEXAI_API_KEY, GOOGLE_CLOUD_PROJECT,
             GOOGLE_CLOUD_LOCATION, GOOGLE_APPLICATION_CREDENTIALS
  fixed_env  none
  systems    none yet (Linux once rule 2 is met)
```

The `clear_env` lists are S16's, unchanged: no program printed or read another variable that
the runs could see. The variable that names the folder is set, never cleared.

## 5. Verdicts

| Row | Linux | macOS | Failing rules |
| --- | --- | --- | --- |
| `codex-acp` | pass | no pass (rule 3 not observable under the sandbox) | — on Linux |
| `kimi` | no pass yet (candidate) | not run (no forcing, R4) | 2 (signed-in side) |
| `gemini` | no pass | no pass | 2, 3 |
| `copilot` | no pass | no pass | 1, 2, 4 |
| `opencode` | no pass | not run | 1 |
| `qwen` | no pass | no pass | 2, 3 |
| `vibe-acp` | no pass | not run | 2, 3 |

## Deviations from the spec (each for the "From the probe" amendments)

1. A2: `codex-acp` has no sign-in, status or sign-out of its own; its companion `codex` does
   them in the same folder. `AccountSpec` needs a `program` (default: the row's program) and
   the row needs `codex` found as well, or the row passes only through ACP `authenticate`
   (`chat-gpt`), which is a browser flow and so not A5's terminal-free case.
2. A1 rule 5 and `fixed_env`: `codex`'s forcing is a config key, not a variable. On Linux the
   default store is already the file (no item with the keyring running). Either Peroun writes
   `cli_auth_credentials_store = "file"` into the empty folder's `config.toml` before the first
   call, or it passes `-c cli_auth_credentials_store="file"` to `codex`; `fixed_env` cannot
   carry it.
3. A2 `status`: a marker may mean signed out (`kimi`'s "No providers configured.",
   `codex`'s "Not logged in") or the exit code may decide (`codex`: 0 signed in, 1 signed
   out). `StatusProbe::Args` should allow an exit-code rule and a signed-out marker.
4. A5 and the recording opener: `kimi` calls `xdg-open`, `copilot` calls `BROWSER` and
   `xdg-open`; both also print the address. The recording opener on Linux must also be an
   `xdg-open` first on PATH, or the guide relies on the printed address only.
5. A5: starting `codex login --device-auth` removes a stored `auth.json` at once. Signing in
   again on a connection that is signed in signs it out even if the new sign-in is stopped;
   the form should say so or ask first.
6. R4 on macOS: a sandbox that denies the security server also breaks TLS for programs that
   use the system's trust store (`codex`: "error sending request"; `copilot`: "no trust roots
   available for TLS"), so rule 3 cannot be observed on macOS under it. A macOS pass needs a
   narrower guard (deny only the keychain files and the data-protection keychain, keep trust
   evaluation) under a new ruling, or a hosted macOS run with a throwaway user.
7. `kimi` rule 2: the signed-in answer of `kimi provider list` and the credential file under
   `credentials/` are known only after a completed sign-in; a completed sign-in with a test
   account the owner provides, or the program's source read for the file name, would close
   it. Until then no `kimi` kind.
8. Caches outside the folder that hold no account data: `kimi`'s Node compile cache, `qwen`'s
   npm cache, `copilot`'s unpacked program and device id, `vibe`'s bytecode. Rule 1 reads
   "sign-in state only in the folder"; `copilot`'s device id is an identifier outside it and
   is counted against rule 1.
