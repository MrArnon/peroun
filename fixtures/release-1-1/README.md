# Release 1.1 fixtures

Synthetic files for Plan 10's tests, made by `make-fixtures.mjs` from literals (`node
fixtures/release-1-1/make-fixtures.mjs` writes every file again). The literals are P10-S1's records
(`docs/spikes/s13-release-1-1-probe.md`, E3, E4, E5 and E12), run in temporary homes, scratch
repositories, local bare remotes, a fake server on `127.0.0.1` and the Linux container, with every
path, name, address, id and time made synthetic: the repositories `/work/sample` and
`/work/remotes/sample.git`, the server `plugin:sample-plugin:flaky`, the addresses
`https://example.invalid/…`, the key `FAKE_KEY_sample_0000`. Nothing here comes from a real session,
account or configuration. Every lane reads these files and never edits them.

| Path | What it is |
| --- | --- |
| `git-failures.json` | git 2.54.0's exit code and output, standard output and error read together in order, per case: a failing `pre-commit`, `commit-msg` and `pre-push` hook (git names none of them; the same through `core.hooksPath`), a hook that is not executable, an empty message, a push refused as `fetch first` and as `non-fast-forward`, a push with `remote.<r>.mirror` set, a publish, a pull that cannot fast-forward and one that does with `pull.rebase=true` and `pull.ff=false`, a pull without an upstream, a refused credential prompt, the three SSH failures in a new session with standard input closed, a switch over local changes and over a name starting with `-`, a held `index.lock`, a hook stopped through its process group, `git apply` skipped outside the top folder, of a changed file and without the no-newline marker, a read with `GIT_NO_LAZY_FETCH`; `check-ref-format --branch` answers, the side order of `rev-list --left-right --count`, and the timings of a commit and a push |
| `mcp-frames.json` | a plugin's server that fails, then can start: the `ready` frames' `mcpServers`, the status answers before and after a reconnect, the second turn's frame, and the owner's case of two sessions with a reconnect in one |
| `account.json` | the protocol's account shapes from its published schema (version 1, stable): the agent's `auth` capability, the client's `auth.terminal`, an agent and a terminal sign-in method, `auth/status` and `logout` requests, the status answers per state, `auth/status_update` |
| `account/*.json` | the default agent program's account commands (E12): the recognised version and commands, the help lines, what each login choice prints (the address replaced), the status answers signed out and with a made-up key, logout signed out, and a session's frames when nobody is signed in |
| `limits/*.json` | P10-S2's plan-limit records (`docs/spikes/s14-plan-limits-probe.md`), written by `limits/make-limits.mjs` from literals with every time, id and path synthetic: `headers.json` the limit header sets the fake model service sent (names from the shipped program, values made up) with the HTTP status of each; `events.json` sessions turn by turn with the `rate_limit_event` that followed each reply (null when none came) under a made-up subscription token, a key, a key helper and a gateway's bearer token; `rejected.json` the frames after a rejected window; `retry.json` the `api_retry` shapes (the limit wait from the library's type, not observed); `account-info.json` `accountInfo()` and the `init` frame's `apiKeySource` per kind of access; `auth-status.json` `claude auth status --json` per state; `usage-method.json` the library's experimental usage method, recorded only |
| `limits/make-limits.mjs` | the script that writes `limits/*.json` |
| `make-fixtures.mjs` | the script that writes the JSON files |
