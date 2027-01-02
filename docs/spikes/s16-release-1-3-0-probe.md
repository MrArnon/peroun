# Spike S16: the 1.3.0 probe (P13-S1)

- Date: 2027-01-01. Machine: macOS 26.7.3, arm64; Rust from the repository toolchain; Node.js
  26.7.0 (Homebrew). Linux: the gate's image `peroun-linux` (Debian 12, systemd 252, Node.js
  24.24.0). Tree: `lane/p13-design` at b9bd4e05.
- Rulings in force: R8 replaces R7. No other agent's program was installed or run (the editor
  shim on PATH included); part 1 is reading only. No browser, no app window, nothing installed;
  the owner's home, configuration, keychain and accounts untouched. Node ran only as
  `node --version`.
- Scratch, outside the repository: `/tmp/peroun-p13-probe/` (the hold program `keepawake/`, the
  Linux scripts `linux/`, the documents read as text `docs/`). Fixtures (synthetic):
  `docs/spikes/s16-fixtures/`.

## 1. Other agents (spec A1): documentation and source, not verified at run time

Every row below is **not verified at run time, so it does not pass A1 in 1.3.0** (R8): A1 needs
runtime evidence. Sources read as text from each project's public repository or documentation;
no AGPL or GPL source was opened; nothing copied. "Forcing" means a documented variable that
puts the credential in the folder when the credential store is available (rule 5, `fixed_env`).

| Row | Folder variable | Credential with the store available | Forcing (`fixed_env`) | Verdict |
| --- | --- | --- | --- | --- |
| `codex-acp` | `CODEX_HOME` (read by the agent core it runs; not named in its README) | `cli_auth_credentials_store` in `$CODEX_HOME/config.toml`: `file` (`auth.json`), `keyring`, `auto` (store when available), `ephemeral`; default not documented | none as a variable; a config key (`-c cli_auth_credentials_store="file"` on the `codex` program) | not verified; no pass |
| `gemini` | `GEMINI_CLI_HOME` (replaces the home: folder is `$GEMINI_CLI_HOME/.gemini`) | OS keychain through `@github/keytar`, service `gemini-cli-oauth`; WSL skips it | `GEMINI_FORCE_FILE_STORAGE=true` (source only, undocumented): encrypted `gemini-credentials.json` in the folder, key from host name and user name | not verified; no pass |
| `copilot` | `COPILOT_HOME`, or `--config-dir` | OS keychain, service `copilot-cli` (not keyed by folder); plaintext `config.json` only with no keychain and consent | none as a variable; config key `storeTokenPlaintext` | not verified; no pass |
| `opencode` | none: config under `$XDG_CONFIG_HOME/opencode`, credentials in SQLite `$XDG_DATA_HOME/opencode/opencode.db`; `OPENCODE_DB` moves the database file only | file (SQLite); no keychain | not needed | not verified; rule 1 not met by the docs |
| `qwen` | `QWEN_HOME` (`QWEN_RUNTIME_DIR` moves runtime files) | file `oauth_creds.json` in the folder; MCP tokens only use the keychain | `QWEN_CODE_FORCE_FILE_STORAGE=true` for MCP tokens (source only) | not verified; no pass |
| `vibe-acp` | `VIBE_HOME` | Python `keyring` (Keychain, Secret Service, Credential Locker), else `$VIBE_HOME/.env` | none documented (`VIBE_TEST_DISABLE_KEYRING=1` is a test hook) | not verified; no pass |
| `kimi` | `KIMI_CODE_HOME` (moves config, sessions, logs, OAuth credentials) | files in `$KIMI_CODE_HOME/credentials/` (0700, files 0600); no keychain code in the repository | not needed | not verified; no pass |

`AccountSpec`: none written (no row passes). The candidates for the plan that brings item 5
back, in order of fit from the docs: `kimi`, `qwen`, then `gemini` and `codex-acp` (each needs
a forcing variable confirmed at run time), then `copilot` and `vibe-acp` (store entries not
keyed by folder). `opencode` needs a second variable for its configuration.

### Variables read (candidate `clear_env`)

- `codex-acp`: `OPENAI_API_KEY`, `CODEX_API_KEY`, `CODEX_ACCESS_TOKEN`, `CODEX_CA_CERTIFICATE`,
  `SSL_CERT_FILE`, `CODEX_HOME`, `CODEX_PATH`, `CODEX_CONFIG`, `MODEL_PROVIDER`,
  `DEFAULT_AUTH_REQUEST`, `INITIAL_AGENT_MODE`, `NO_BROWSER`, `APP_SERVER_LOGS`; plus any
  provider's `env_key` named in its config.
- `gemini`: `GEMINI_API_KEY`, `GOOGLE_API_KEY`, `GOOGLE_CLOUD_PROJECT`, `GOOGLE_CLOUD_PROJECT_ID`,
  `GOOGLE_CLOUD_LOCATION`, `GOOGLE_GENAI_USE_VERTEXAI`, `GOOGLE_APPLICATION_CREDENTIALS`,
  `GOOGLE_GEMINI_BASE_URL`, `GOOGLE_VERTEX_BASE_URL`, `GOOGLE_GENAI_API_VERSION`, `GEMINI_MODEL`,
  `GEMINI_CLI_HOME`, `GEMINI_CLI_TRUSTED_FOLDERS_PATH`, `GEMINI_CLI_TRUST_WORKSPACE`,
  `GEMINI_SYSTEM_MD`, `GEMINI_SANDBOX`, `GEMINI_TELEMETRY_OTLP_ENDPOINT`,
  `GEMINI_TELEMETRY_TARGET`, `OTLP_GOOGLE_CLOUD_PROJECT`, `GEMINI_FORCE_FILE_STORAGE`. It also
  loads `.env` files from the workspace and home, which a cleared environment does not stop.
- `copilot`: `COPILOT_GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_TOKEN`, `COPILOT_GH_HOST`, `GH_HOST`,
  `COPILOT_PROVIDER_BASE_URL`, `COPILOT_PROVIDER_API_KEY`, `COPILOT_PROVIDER_API_KEY_COMMAND`,
  `COPILOT_PROVIDER_BEARER_TOKEN`, `COPILOT_PROVIDER_TYPE`, `COPILOT_PROVIDER_GHES_HOST`,
  `COPILOT_PROVIDERS_CONFIG`, `COPILOT_MODEL`, `COPILOT_HOME`, `COPILOT_OFFLINE`; it falls back
  to the `gh` program's sign-in (its own folder, `GH_CONFIG_DIR`).
- `opencode`: `OPENCODE_CONFIG`, `OPENCODE_CONFIG_DIR`, `OPENCODE_CONFIG_CONTENT`,
  `OPENCODE_CLI_CONFIG_CONTENT`, `OPENCODE_DB`, `OPENCODE_MODEL`, and every provider's key
  variable (it lists environment keys as "environment" connections), an open-ended set.
- `qwen`: `OPENAI_API_KEY`, `OPENAI_BASE_URL`, `OPENAI_MODEL`, `DASHSCOPE_API_KEY`,
  `QWENCLOUD_API_KEY`, `QWENCLOUD_TOKEN_PLAN_API_KEY`, `BAILIAN_CODING_PLAN_API_KEY`,
  `BAILIAN_TOKEN_PLAN_API_KEY`, `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL`, `GEMINI_API_KEY`,
  `GOOGLE_API_KEY`, `GOOGLE_CLOUD_PROJECT`, `GOOGLE_GENAI_USE_VERTEXAI`, `OPENROUTER_API_KEY`,
  `QWEN_HOME`, `QWEN_RUNTIME_DIR`, `QWEN_MODEL`, `QWEN_TELEMETRY_ENDPOINT`,
  `QWEN_TELEMETRY_OTLP_ENDPOINT`, `QWEN_CODE_SYSTEM_SETTINGS_PATH`,
  `QWEN_CODE_SYSTEM_DEFAULTS_PATH`, `QWEN_CODE_FORCE_FILE_STORAGE`.
- `vibe-acp`: `MISTRAL_API_KEY`, `VIBE_HOME`, `VIBE_AUTH_MECHANISM`, `VIBE_CUSTOM_CONSOLE_URL`,
  `VIBE_ENABLE_TELEMETRY`, `VIBE_STRICT_CONFIG`, plus each provider's configured key variable.
- `kimi`: `KIMI_API_KEY`, `KIMI_BASE_URL`, `KIMI_CODE_BASE_URL`, `KIMI_CODE_OAUTH_HOST`,
  `KIMI_OAUTH_HOST`, `KIMI_CODE_HOME`, `KIMI_CODE_CUSTOM_HEADERS`, `KIMI_CODE_REGION_MARKER`,
  the `KIMI_MODEL_*` family (`NAME`, `API_KEY`, `PROVIDER_TYPE`, `BASE_URL` and more),
  `ANTHROPIC_API_KEY`, `ANTHROPIC_BASE_URL`, `OPENAI_API_KEY`, `OPENAI_BASE_URL`,
  `AWS_BEARER_TOKEN_BEDROCK`, `AWS_REGION`, `AWS_DEFAULT_REGION`, `AWS_PROFILE`,
  `AWS_BEDROCK_BASE_URL`, `GOOGLE_API_KEY`, `VERTEXAI_API_KEY`, `GOOGLE_CLOUD_PROJECT`,
  `GOOGLE_CLOUD_LOCATION`, `GOOGLE_APPLICATION_CREDENTIALS`.

### Sign-in, status, sign-out (from the docs)

| Row | Sign-in | Status without sign-in | Sign-out |
| --- | --- | --- | --- |
| `codex-acp` | ACP authenticate: the vendor's account (browser; `NO_BROWSER=1` hides it), API key; `codex login`, `codex login --device-auth` (the separate `codex` program) | `codex login status` (`codex` program) | `codex logout` |
| `gemini` | `/auth signin` in the terminal UI (browser); ACP auth methods | none as a command | `/auth signout` (alias `logout`), terminal UI only |
| `copilot` | `copilot login` (`--web-flow`, `--device-code`), `/login` | `/user` in the terminal UI | `/logout` in the terminal UI |
| `opencode` | `opencode auth login [provider] [--method key]` | `opencode auth list` | `opencode auth logout <provider> <name>` |
| `qwen` | `/auth` (`/login`) in the terminal UI (browser); `qwen auth` removed | `/doctor` in the terminal UI | `/logout` |
| `vibe-acp` | first run of `vibe` (account in browser, or key); ACP prompts | none documented | none documented: the folder's removal (leaves a keyring item) |
| `kimi` | `kimi login` (device code: prints the address and code to stderr; exit 0 or 1), `/login` | none as a command; ACP `authenticate` (`login`) answers `authRequired` without a token | `/logout`, ACP `logout`; or the folder's removal |

### Row corrections found while reading (for `rows.rs`, not made here)

- `codex-acp`: the `zed-industries/codex-acp` repository is archived; it points to
  `agentclientprotocol/codex-acp` (Apache-2.0) and the npm package `@agentclientprotocol/codex-acp`.
- `kimi`: the Python `kimi-cli` (Apache-2.0, `uv`) is archived and "will stop working". The row
  (`kimi acp`, npm, MIT) matches its successor command-line tool (`@moonshot-ai/kimi-code`, MIT), so
  the row stands; the task file's `uv tool install` for `kimi` is stale.
- `copilot`: no public source; only its documentation and changelog were read.

## 2. Keep-awake (spec K2)

### macOS: observed

A small Rust program (`extern "C"` to IOKit and CoreFoundation, no crate) creates both
assertions with `IOPMAssertionCreateWithName(type, 255 /* kIOPMAssertionLevelOn */, name, &id)`
and the name "AI sessions are working". Three runs, each hold at most 8 s:

| Run | While held (`pmset -g assertions`) | After |
| --- | --- | --- |
| A: release both, then wait 3 s, exit | both lines under the pid (fixture `pmset-assertions-held.txt`); create returned 0 | none for the pid before exit; `IOPMAssertionRelease` returned 0 |
| B: exit without release | both lines | none after exit |
| C: `kill -9` at 2 s | both lines | none after the kill |

So the assertions end with the process on every exit, as K2 assumes; the display assertion is a
second, separate id, as the table says.

### Linux: observed in the gate's image (isolated)

`docker run --rm -i --network none -e HOME=/tmp/h peroun-linux sh -s < inhibit.sh` (no mount at
all: Docker Desktop does not share `/tmp`, so the script came on stdin; I-N2 asked for only the
probe folder mounted, and no mount is narrower).

- `systemd-inhibit` exists (`/usr/bin`, systemd 252). **`--no-ask-password` is refused**:
  `systemd-inhibit: unrecognized option '--no-ask-password'`, exit 1 at once. The man pages list
  the option from systemd 257 only (checked 249, 252, 255, 256: absent; 257, 258: present). Ubuntu
  22.04 ships 249 and 24.04 ships 255, so K2's command fails on every supported Ubuntu.
- Without the option and with no logind (PID 1 is `sh`, no system bus): `Failed to connect to bus:
  No such file or directory`, exit 1 at once; the child never starts.
- `systemd-inhibit --list`: the same message, exit 1.
- A hosted Linux runner (Ubuntu 24.04, systemd 255) runs systemd and logind, but the runner's
  process has no logind session; whether polkit lets it take an idle lock is the lane's check
  there (not run here).

### Windows: read

`windows` 0.101.0 (the locked version the app uses), feature `Win32_System_Power`
(`= ["Win32_System"]`): `pub unsafe fn SetThreadExecutionState(esflags: EXECUTION_STATE) ->
EXECUTION_STATE`; `EXECUTION_STATE(pub u32)` with `BitOr`; `ES_CONTINUOUS = 0x8000_0000`,
`ES_SYSTEM_REQUIRED = 1`, `ES_DISPLAY_REQUIRED = 2`. A return of 0 means failure.

### The quit reason (spec Q1): tao 0.38.0, read

- macOS: tao's delegate has no `applicationShouldTerminate:`; `applicationWillTerminate:` calls
  `AppState::exit`, which sends `LoopDestroyed` only. A logout's quit Apple event and any
  `terminate:` therefore end the app with no `ExitRequested` and cannot be held. Telling a logout
  apart would need the quit Apple event's `kAEQuitReason` in a handler of our own (through
  `objc2`, already in the lock file, not a direct dependency): not possible in tao itself.
- Windows: `WM_QUERYENDSESSION` is not handled ("We don't process `WM_QUERYENDSESSION` yet");
  `WM_ENDSESSION` with `wParam` TRUE calls `loop_destroyed()` then `std::process::exit(0)`. A
  shutdown or logout never reaches `ExitRequested` and Peroun's exit handlers after the loop do
  not run.
- Linux: tao has no session-end handling; the session manager's close reaches the window as a
  close request (re-review m-5) or the process ends.
- So Q1's rule holds without a new crate: only Peroun's own quit paths set `user_quit`; a system
  exit is never held because it never arrives as a holdable request. Q2's `quit: true` on
  `RunEvent::Exit` does not run on a Windows shutdown (exit inside the window procedure) or a
  macOS `terminate:`, so those records read "stopped unexpectedly".

### The notification sound (spec C4): tauri-plugin-notification 2.8.1, read

The builder has `.sound(impl Into<String>)` only; there is no `.sound(None)`: no call is the
silent form. The plugin passes the string to notify-rust 4.19.1 `sound_name`.

| System | No call | `.sound("default")` | The system's default sound |
| --- | --- | --- | --- |
| macOS (mac-notification-sys 0.6.16) | no sound name: silent | `soundName = "default"`, a name with no sound file | `.sound("NSUserNotificationDefaultSoundName")` |
| Windows (tauri-winrt-notification 0.8.1) | `<audio silent="true"/>`: silent | `Sound::from_str` is case-sensitive, so "default" fails and the toast is silent | `.sound("Default")`: no `<audio>` element, the system's default |
| Linux (notify-rust) | no `sound-name` hint; the server decides | hint `sound-name=default`, not a theme name | hint `message-new-instant` (the sound theme's name); servers may ignore hints |

## 3. Node paths (spec N1)

### This machine

Present: `/opt/homebrew/bin/node` (link to `../Cellar/node/26.7.0/bin/node`). Absent:
`~/.volta/bin`, `~/.nvm/versions/node`, `~/.local/share/mise/shims`, `~/.asdf/shims`,
`~/.nodenv/shims`, fnm's folders (`~/.local/share/fnm`, `~/Library/Application Support/fnm`,
`~/.fnm`), `~/n/bin`, `/usr/local/bin/node`. None of `N_PREFIX`, `FNM_DIR`, `VOLTA_HOME`,
`MISE_DATA_DIR`, `ASDF_DATA_DIR`, `NVM_DIR`, `NODENV_ROOT` is set.
`env -i PATH=/usr/bin:/bin /opt/homebrew/bin/node --version` from a fresh empty folder: `v26.7.0`,
exit 0, 0.044 s, the folder still empty. The gate's image: `/usr/local/bin/node`, `v24.24.0`.

### From each manager's own documentation

- volta: `$VOLTA_HOME/bin`, default `~/.volta/bin`; Windows `VOLTA_HOME` default
  `%LOCALAPPDATA%\Volta`, shims `%VOLTA_HOME%\bin`, binaries `Program Files\Volta`. As the table.
- nvm: `NVM_DIR` defaults to **`$XDG_CONFIG_HOME/nvm` when `XDG_CONFIG_HOME` is set**, else
  `~/.nvm` (its `install.sh`). The table misses the first and `$NVM_DIR` itself.
- nvm-windows: `%NVM_HOME%` and `%NVM_SYMLINK%`; as the table.
- fnm: `$FNM_DIR`, else `$XDG_DATA_HOME/fnm`, else `~/.local/share/fnm` (Linux) or
  `~/Library/Application Support/fnm` (macOS); a legacy `~/.fnm`; Windows `%APPDATA%\fnm`. The
  table's "fnm's `aliases/default/bin`" needs these roots named.
- mise: data `$MISE_DATA_DIR`, else `$XDG_DATA_HOME/mise`, else `~/.local/share/mise`
  (Windows `%LOCALAPPDATA%\mise`); shims `shims/` or `MISE_SHIMS_DIR`; installs on Windows in
  `%LOCALAPPDATA%\mise\i`.
- asdf: `$ASDF_DATA_DIR`, default `~/.asdf`, shims in `shims/`. nodenv: `$NODENV_ROOT`, default
  `~/.nodenv`, shims in `shims/`.
- n: `N_PREFIX`, default **`/usr/local`** (so `/usr/local/bin`); `~/n` is the separate
  `n-install` script's default. The Linux row lacks `/usr/local/bin`.
- Scoop: `nodejs-lts` and `nodejs` (26.15.1 today) declare no `bin` shim; they add
  `apps\<name>\current` and its `bin` to PATH. **`%USERPROFILE%\scoop\shims` holds no
  `node.exe`**; the folder is `%USERPROFILE%\scoop\apps\nodejs-lts\current` (or `nodejs`), or under
  `%SCOOP%` when set.
- winget `OpenJS.NodeJS.LTS`: the MSI installs to `%ProgramFiles%\nodejs`; as the table.

### Shims that fetch (DR-S-I9, re-review m-2): read, not run

The shim tools were not installed in the container (R8: no third-party installs), so this is
from documentation and source only.

- **mise fetches**: "When a shim cannot find the configured version, it installs it, as long as
  `not_found_auto_install` is on" (default true; `auto_install` default true, `MISE_AUTO_INSTALL`).
  Its global config applies in any folder.
- **volta fetches a pinned version**: `Platform::checkout` calls `ensure_fetched` for the
  project's Node, and the project is found by walking up to a `package.json`. An empty folder
  with no `package.json` above it uses the default; with none installed it fails.
- asdf and nodenv document no fetch: an unset or missing version is an error.

### `node --version` form (20, 22, 24, 26)

The CLI reference: `-v`, `--version` prints the version (added v0.1.3). Each line is `v` and
`major.minor.patch` (the changelogs' newest: 20.20.2, 22.24.0, 24.24.0, 26.15.1; observed
`v26.7.0`, `v24.24.0`). Fixture `node-version-lines.txt`. Nightly and release-candidate builds add
a suffix (`-nightly…`, `-rc.N`), which the parser should accept after the patch.

### The cask (N4)

`brew style` was not run: Homebrew's RuboCop gems are not in its vendor folder, and `brew style`
would install them. The Cask Cookbook: `depends_on` may appear more than once, "order them
alphabetically by dependency type and then value" (so `formula:` before `macos:`); `depends_on
macos: :sonoma` declares the minimum release; `depends_on formula:` takes a formula name.

## Deviations from the spec (each for the "From the probe" amendments)

1. A1 to A6 (items 5): no row passes; no `AccountSpec` in 1.3.0 (R8). The tables above are kept
   for the plan that brings item 5 back.
2. K2 Linux: drop `--no-ask-password` (systemd 257+ only), or pass it only when
   `systemd-inhibit --help` lists it. A child that exits within the settle is "no hold" with a
   note, since a missing logind or bus ends it at once with exit 1.
3. Q1 and Q2: a macOS `terminate:` or logout and a Windows `WM_ENDSESSION` end the process
   without `ExitRequested` or `RunEvent::Exit`; Q2's records then read "stopped unexpectedly".
   Limits should say so; no new crate.
4. C4: pass `"NSUserNotificationDefaultSoundName"` on macOS, `"Default"` on Windows and
   `"message-new-instant"` on Linux for a sound; make no `.sound` call for silence. `"default"`
   plays nothing on macOS and Windows.
5. N1 table: add `$NVM_DIR` and `$XDG_CONFIG_HOME/nvm/versions/node/v*/bin`; name fnm's roots
   (`$FNM_DIR`, `$XDG_DATA_HOME/fnm`, the macOS and legacy ones); add `/usr/local/bin` on Linux;
   replace Windows `%USERPROFILE%\scoop\shims` with `%USERPROFILE%\scoop\apps\nodejs-lts\current`
   and `...\nodejs\current` (and `%SCOOP%`); `MISE_DATA_DIR`/`VOLTA_HOME`/`ASDF_DATA_DIR`/
   `NODENV_ROOT` when set.
6. N1 shims (m-2): mise's shims leave the table; read behind them to the newest
   `<mise data>/installs/node/*/bin/node` (Windows `i\` too). Volta's shim stays only because the
   check runs in a fresh empty temporary folder with no `package.json` above it; say so in N1.
7. N4: order the two `depends_on` lines `formula:` then `macos:`; `brew style` stays the
   release lane's check on a machine with Homebrew's gems.
