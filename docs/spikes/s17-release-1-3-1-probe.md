# Spike S17: the 1.3.1 probe (P14-S1)

- Date: 2027-01-02. Host: macOS, arm64, Node.js 26 (Homebrew). Linux: a probe image built
  on the gate's image `peroun-linux` (Debian 12, Node.js 24.24.0, arm64) with `dbus`,
  `gnome-keyring`, `libsecret-tools` added. Tree: `lane/p14-s1` at e41ed119.
- Rulings in force: P14 R1 to R4 (the owner approved the installs), P13 R5 and R18; round 2
  (section 6) under P14 R5. Where section 6 differs from sections 4 and 5, section 6 holds.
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

## 6. Round 2 (P14 R5)

Date: 2027-01-02, same host, same macOS prefix (`/tmp/peroun-p14-probe/mac/p`, `kimi`
2.12.0 added there the same way; its install script runs only for a global install, so it did
nothing). Logs: `/tmp/peroun-p14-probe/out2/` (the sign-in starts' real codes stay there).

### What changed in the method

- The sandbox profile keeps only three denials: the security agent (the program that would
  show a keychain prompt), `/usr/bin/open` and `/usr/bin/security`, and every read and write
  under the owner's home. The security server and trust evaluation are allowed, so TLS works.
  The throwaway HOME, XDG folders, TMPDIR and the folder are under `mac/runs2/<row>`, outside
  the owner's home.
- File storage forced: `codex` by a `config.toml` in its own `CODEX_HOME` with
  `cli_auth_credentials_store = "file"`; `gemini` by `GEMINI_FORCE_FILE_STORAGE=true`; `qwen`
  by `QWEN_CODE_FORCE_FILE_STORAGE=true`; `kimi` needs none (below).
- Keychain record: before and after each row, the modification time and size of every file
  under `~/Library/Keychains` (`stat` only; the files were never opened or read). A control
  window of 90 s with nothing running came first in each batch: unchanged every time.
- The recording opener: `open` and `xdg-open` first on PATH exit 1 and log the call;
  `BROWSER=/bin/false`; `/usr/bin/open` denied by the profile.
- The sign-in start runs in a pty (`script -q -F`, 20 s, then SIGINT, then ended). The first
  batch used `script -q` without `-F`, which kept no output when the program was ended; that
  batch's keychain record (unchanged for `codex-acp` and `kimi`) is kept, its sign-in output
  is not, and the batch was run again.
- Steps as in round 1: version, status (for `codex` a fake key `sk-FAKE-…` stored and the
  status again), the sign-in start, `initialize` over ACP, the sign-out, the status again, the
  folder after each step, files new outside the folder, opener calls.

### Results per row on macOS

| Row | Rule 1 folder | Rule 2 status | Rule 3 sign-in | Rule 4 sign-out | Rule 5 store | macOS |
| --- | --- | --- | --- | --- | --- | --- |
| `codex-acp` (with `codex`) | every write in `CODEX_HOME` | `codex login status` exit 1 "Not logged in"; with the fake key exit 0 "API key configured - sk-FAKE-***-0000" | `codex login --device-auth` prints the address and a one-time code (15 minutes), then waits; no opener call | `codex logout` exit 0, `auth.json` gone, status exit 1 | fake key in `auth.json` (0600) in the folder; keychain files unchanged in both batches | pass |
| `kimi` | `KIMI_CODE_HOME` (`config.toml`, `device_id`, `experimental-migrations.json`, `region.json`, `telemetry/`); outside only Node's compile cache `$HOME/Library/Caches/kimi-code/compile/…` (no account data) | `kimi provider list` exit 0 "No providers configured." signed out (runtime); signed-in answer from the source (below) | `kimi login` prints "Opening browser for … device login: <address>?user_code=<code>", the code, "Code expires in 1800s.", then waits; it calls `open <address>` (the recording opener) | no command; the folder's removal | no keychain code in the program (source); keychain files unchanged in both batches | pass |
| `gemini` | `GEMINI_CLI_HOME/.gemini` | no status command | the terminal UI starts ready, no sign-in prompt in 20 s | none outside the terminal UI | first run: `login.keychain-db`'s modification time changed (size the same); second run: unchanged | no pass (2, 3, 5) |
| `qwen` | the folder; outside the npm cache and log in `$HOME/.npm` and Node's compile cache in TMPDIR | no status command | the "Connect a Provider" menu, needs input | none outside the terminal UI | unchanged | no pass (2, 3) |

ACP `initialize` on macOS gave the same methods as on Linux for all four rows (`codex-acp`:
`api-key`, `chat-gpt`; `kimi`: one `login`, `type: "terminal"`; `gemini`: four; `qwen`: one).
`codex login --device-auth` again removed the stored `auth.json` at the start, before any
approval (deviation 5 holds on macOS). The keychain change in `gemini`'s first run is not
explained: the control windows before and after were unchanged, the second run was unchanged,
and R5 counts any change, so `gemini` fails rule 5 on macOS as well.

### `kimi`: source evidence (read only)

Source: the published package `@moonshot-ai/kimi-code` 2.12.0 (MIT), its bundled
`dist/app.mjs` and its macOS native module, read in place; nothing copied into the repository.

- Credential file: the sign-in's token store is a file store rooted at
  `$KIMI_CODE_HOME/credentials` (folder 0700), one `<name>.json` per token (0600, written to a
  temporary name and renamed). The default token key `oauth/kimi-code` maps to the name
  `kimi-code`, so the file is `credentials/kimi-code.json`. A key for another sign-in host or
  address (`KIMI_CODE_OAUTH_HOST`, `KIMI_CODE_BASE_URL`, both in `clear_env`) would be
  `credentials/kimi-code-env-<16 hex>.json`.
- No other store: the bundle names no keychain or secret-service library, and the macOS native
  module links only the system's window, graphics and base frameworks, not its security one.
- Signed-in answer: a completed sign-in writes the provider `managed:kimi-code` (`type:
  "kimi"`, with its `oauth` reference) into the folder's `config.toml`; signing out removes it.
  `kimi provider list` prints one line per provider, `<id>  type=<type>  models=<n>
  source=<source>`, then "Default model: …" when one is set, and "No providers configured."
  when there is none; exit 0 either way.
- The sign-in prints "Logged in to …" (or a workspace label) and exits 0 when it completes,
  "Login cancelled." on SIGINT, and "Login failed: …" otherwise (exit 1).
- No sign-out subcommand: `login`, `provider`, `doctor` and the others, no `logout`.

Rule 2 decision: passes. The signed-out answer is observed at run time on both systems ("No
providers configured.", exit 0); the signed-in answer is the line that begins
`managed:kimi-code  type=kimi`, from the source. Limit: that line follows the config entry
the sign-in writes, not the token's validity, so an expired or revoked token still reads as
signed in until a run fails.

### Final account specs

Fields: `program` (the companion that runs sign-in, status and sign-out, found like the row's
own command; default the row's program), `fixed_env`, `fixed_config` (a file and key Peroun
writes into the connection's own folder before every call), `status` (arguments, exit-code
rule, markers) and `systems`. `home_var`, `sign_in`, `sign_out` and `clear_env` as in
section 4.

```text
codex-acp (passes: Linux, macOS)
  program       codex
  home_var      CODEX_HOME
  fixed_env     none
  fixed_config  config.toml: cli_auth_credentials_store = "file"
  sign_in       ["login", "--device-auth"]
  status        args ["login", "status"]
                exit 0            -> signed in  (marker seen: "API key configured")
                exit 1 + marker   -> signed out (marker "Not logged in")
                anything else     -> unknown (shown as an error, not as signed out)
  sign_out      Some(["logout"])
  clear_env     section 4's list, unchanged
  systems       [Linux, macOS]

kimi (passes: Linux, macOS)
  program       kimi (its own)
  home_var      KIMI_CODE_HOME
  fixed_env     none
  fixed_config  none
  sign_in       ["login"]
  status        args ["provider", "list"]
                exit 0 + a line beginning "managed:kimi-code  type=kimi" -> signed in (source)
                exit 0 + "No providers configured."                      -> signed out (run)
                anything else                                            -> unknown
  credential    credentials/kimi-code.json (source)
  sign_out      None (the folder's removal)
  clear_env     section 4's list, unchanged
  systems       [Linux, macOS]
```

On Linux `codex` already stores to the file by default; the `fixed_config` is written there
too so one spec serves both systems. The key must be written before the first call, since the
first call creates the folder's other files.

### Verdicts after round 2

| Row | Linux | macOS | Failing rules |
| --- | --- | --- | --- |
| `codex-acp` (with `codex`) | pass | pass | — |
| `kimi` | pass (rule 2 signed-in side from the source) | pass (same) | — |
| `gemini` | no pass | no pass | 2, 3 (and 5 on macOS) |
| `copilot` | no pass | not run in round 2 (fails 1, 2, 4 on Linux already) | 1, 2, 4 |
| `opencode` | no pass | not run | 1 |
| `qwen` | no pass | no pass | 2, 3 |
| `vibe-acp` | no pass | not run | 2, 3 |

Deviations after round 2: 1 (`program`) and 2 (`fixed_config`) are met by R5's fields; 3
(exit-code rule and signed-out marker) is in the specs above; 4 (`xdg-open` on Linux, and
`kimi` calls `open` on macOS, which the recording opener caught) and 5 (a started sign-in
removes `auth.json`) stand; 6 is closed by R5 (TLS works with the security server allowed,
and the keychain files did not change for the two passing rows); 7 is closed by the source
read, with the limit written above; 8 stands.
