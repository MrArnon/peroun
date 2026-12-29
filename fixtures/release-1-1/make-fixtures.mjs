// Writes fixtures/release-1-1/{git-failures,mcp-frames,account}.json and account/*.json from the
// literals below: P10-S1's records (E3, E4, E5, E12) with every path, name, address, id and time
// made synthetic. `node fixtures/release-1-1/make-fixtures.mjs` writes the files again.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
const write = (name, value) => {
  mkdirSync(dirname(join(root, name)), { recursive: true });
  writeFileSync(join(root, name), json(value));
};

const REMOTE = "/work/remotes/sample.git";
const HINT_FETCH_FIRST = [
  "hint: Updates were rejected because the remote contains work that you do not",
  "hint: have locally. This is usually caused by another repository pushing to",
  "hint: the same ref. If you want to integrate the remote changes, use",
  "hint: 'git pull' before pushing again.",
  "hint: See the 'Note about fast-forwards' in 'git push --help' for details.",
];
const SSH_TAIL = [
  "fatal: Could not read from remote repository.",
  "",
  "Please make sure you have the correct access rights",
  "and the repository exists.",
];

// Each case: git's arguments, its exit code and standard output and error read together, in order.
const gitFailures = {
  git: "2.54.0",
  read: "stdout and stderr through one pipe, in the order git wrote them",
  cases: {
    preCommitFails: {
      hook: "pre-commit",
      hookScript: [
        "echo 'out line 1'",
        "echo 'err line 1' >&2",
        "echo 'out line 2'",
        "echo 'err line 2' >&2",
        "exit 1",
      ],
      args: ["commit", "-F", "-"],
      exit: 1,
      lines: ["out line 1", "err line 1", "out line 2", "err line 2"],
      gitNamesTheHook: false,
      sameThroughHooksPath: true,
    },
    commitMsgFails: {
      hook: "commit-msg",
      hookScript: ["echo 'message refused' >&2", "exit 1"],
      args: ["commit", "-F", "-"],
      exit: 1,
      lines: ["message refused"],
      gitNamesTheHook: false,
      sameThroughHooksPath: true,
    },
    hookNotExecutable: {
      hook: "pre-commit",
      args: ["commit", "-F", "-"],
      exit: 0,
      lines: [
        "hint: The '.git/hooks/pre-commit' hook was ignored because it's not set as executable.",
        "hint: You can disable this warning with `git config set advice.ignoredHook false`.",
        "[main 0000001] Sample subject",
        " 1 file changed, 1 insertion(+)",
      ],
    },
    emptyMessage: {
      args: ["commit", "-F", "-"],
      stdin: "",
      exit: 1,
      lines: ["Aborting commit due to empty commit message."],
      note: "with -F the message is cleaned of white space only: a line starting with # is kept and commits",
    },
    prePushFails: {
      hook: "pre-push",
      hookScript: ["echo 'pre-push says no' >&2", "exit 1"],
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--end-of-options",
        "origin",
        "HEAD:refs/heads/main",
      ],
      exit: 1,
      lines: ["pre-push says no", `error: failed to push some refs to '${REMOTE}'`],
      gitNamesTheHook: false,
      sameThroughHooksPath: true,
    },
    pushRejectedFetchFirst: {
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--end-of-options",
        "origin",
        "HEAD:refs/heads/main",
      ],
      exit: 1,
      lines: [
        `To ${REMOTE}`,
        " ! [rejected]        HEAD -> main (fetch first)",
        `error: failed to push some refs to '${REMOTE}'`,
        ...HINT_FETCH_FIRST,
      ],
    },
    pushRejectedNonFastForward: {
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--end-of-options",
        "origin",
        "HEAD:refs/heads/main",
      ],
      exit: 1,
      lines: [
        `To ${REMOTE}`,
        " ! [rejected]        HEAD -> main (non-fast-forward)",
        `error: failed to push some refs to '${REMOTE}'`,
        "hint: Updates were rejected because the tip of your current branch is behind",
        "hint: its remote counterpart. If you want to integrate the remote changes,",
        "hint: use 'git pull' before pushing again.",
        "hint: See the 'Note about fast-forwards' in 'git push --help' for details.",
      ],
    },
    pushWithMirrorConfigured: {
      config: { "remote.origin.mirror": "true" },
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--end-of-options",
        "origin",
        "HEAD:refs/heads/main",
      ],
      exit: 128,
      lines: ["fatal: --mirror can't be combined with refspecs"],
    },
    publishNewBranch: {
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--set-upstream",
        "--end-of-options",
        "origin",
        "HEAD:refs/heads/sample-branch",
      ],
      exit: 0,
      lines: [
        `To ${REMOTE}`,
        " * [new branch]      HEAD -> sample-branch",
        "branch 'sample-branch' set up to track 'origin/sample-branch'.",
      ],
    },
    pullDiverged: {
      config: { "pull.rebase": "true", "pull.ff": "false" },
      args: ["pull", "--no-rebase", "--ff-only"],
      exit: 128,
      lines: [
        "hint: Diverging branches can't be fast-forwarded, you need to either:",
        "hint:",
        "hint: \tgit merge --no-ff",
        "hint:",
        "hint: or:",
        "hint:",
        "hint: \tgit rebase",
        "hint:",
        'hint: Disable this message with "git config set advice.diverging false"',
        "fatal: Not possible to fast-forward, aborting.",
      ],
    },
    pullFastForwards: {
      config: { "pull.rebase": "true", "pull.ff": "false" },
      args: ["pull", "--no-rebase", "--ff-only"],
      exit: 0,
      lines: [
        "Updating 0000001..0000002",
        "Fast-forward",
        " o.txt | 1 +",
        " 1 file changed, 1 insertion(+)",
        " create mode 100644 o.txt",
      ],
      note: "the flags win over pull.rebase and pull.ff: a fast-forward and no merge commit",
    },
    pullNoUpstream: {
      args: ["pull", "--no-rebase", "--ff-only"],
      exit: 1,
      lines: [
        "There is no tracking information for the current branch.",
        "Please specify which branch you want to merge with.",
        "See git-pull(1) for details.",
        "",
        "    git pull <remote> <branch>",
        "",
        "If you wish to set tracking information for this branch you can do so with:",
        "",
        "    git branch --set-upstream-to=origin/<branch> sample-branch",
        "",
      ],
    },
    credentialPromptRefused: {
      env: { GIT_TERMINAL_PROMPT: "0" },
      server: "127.0.0.1 answering 401 with WWW-Authenticate: Basic",
      args: [
        "push",
        "--no-follow-tags",
        "--recurse-submodules=no",
        "--end-of-options",
        "http://127.0.0.1:40000/sample.git",
        "HEAD:refs/heads/main",
      ],
      exit: 128,
      lines: [
        "fatal: could not read Username for 'http://127.0.0.1:40000': terminal prompts disabled",
      ],
      elapsedMs: 52,
    },
    sshPermissionDenied: {
      env: { GIT_SSH_COMMAND: "<fake ssh>", SSH_ASKPASS_REQUIRE: "never" },
      stdin: "closed",
      session: "new",
      exit: 128,
      lines: ["Permission denied (publickey).", ...SSH_TAIL],
      elapsedMs: 254,
    },
    sshHostKeyFailed: {
      env: { GIT_SSH_COMMAND: "<fake ssh>", SSH_ASKPASS_REQUIRE: "never" },
      stdin: "closed",
      session: "new",
      exit: 128,
      lines: ["Host key verification failed.", ...SSH_TAIL],
      elapsedMs: 51,
    },
    sshPassphraseAsked: {
      env: { GIT_SSH_COMMAND: "<fake ssh reading /dev/tty>", SSH_ASKPASS_REQUIRE: "never" },
      stdin: "closed",
      session: "new",
      exit: 128,
      lines: [
        "Enter passphrase for key '/work/keys/id_sample': <fake ssh>: line 3: /dev/tty: Device not configured",
        "",
        "sample@example.invalid: Permission denied (publickey).",
        ...SSH_TAIL,
      ],
      elapsedMs: 65,
      note: "a prompt read from the terminal fails at once in a new session; one read from standard input would wait on git's pipe",
    },
    switchOverLocalChanges: {
      args: ["switch", "--no-guess", "--end-of-options", "other"],
      exit: 1,
      lines: [
        "error: Your local changes to the following files would be overwritten by checkout:",
        "\to.txt",
        "Please commit your changes or stash them before you switch branches.",
        "Aborting",
      ],
    },
    switchDashName: {
      args: ["switch", "--no-guess", "--end-of-options", "-dash"],
      exit: 128,
      lines: ["fatal: invalid reference: -dash"],
      note: "--end-of-options is accepted; the name is read as a name",
    },
    busyIndexLock: {
      args: ["commit", "-F", "-"],
      exit: 128,
      lines: [
        "fatal: Unable to create '/work/sample/.git/index.lock': File exists.",
        "",
        "Another git process seems to be running in this repository, or the lock file may be stale",
      ],
    },
    timeoutStopped: {
      hook: "pre-commit",
      hookScript: ["sleep 60 &", "wait"],
      stoppedAfterMs: 2000,
      exit: "signal 9",
      lines: [],
      hookEnded: true,
      hookChildEnded: true,
      indexLockLeft: false,
      note: "the process group (and the session wrapper) ends git, the hook and its child; no lock stays",
    },
    applySkippedOutsideTop: {
      args: ["apply", "--cached", "-v", "<patch>"],
      cwd: "a subfolder",
      exit: 0,
      lines: ["Skipped patch 'f.txt'."],
      note: "from a subfolder git skips the path and exits 0; run in the top folder",
    },
    applyChangedFile: {
      args: ["apply", "-R", "<patch>"],
      exit: 1,
      lines: ["error: patch failed: f.txt:1", "error: f.txt: patch does not apply"],
    },
    applyMarkerDropped: {
      args: ["apply", "--cached", "--check", "<patch without the no-newline marker>"],
      exit: 1,
      lines: ["error: patch failed: nonl.txt:1", "error: nonl.txt: patch does not apply"],
    },
    noLazyFetch: {
      env: { GIT_NO_LAZY_FETCH: "1" },
      args: ["log", "-1", "--stat"],
      exit: 128,
      lines: [
        "warning: lazy fetching disabled; some objects may not be available",
        "fatal: could not fetch <blob> from promisor remote",
      ],
    },
  },
  checkRefFormatBranch: {
    "feature/one": { exit: 0, out: "feature/one" },
    "bad..name": { exit: 128, out: "fatal: 'bad..name' is not a valid branch name" },
    "has space": { exit: 128, out: "fatal: 'has space' is not a valid branch name" },
    "-starts-with-dash": {
      exit: 128,
      out: "fatal: '-starts-with-dash' is not a valid branch name",
    },
    "@{-1}": { exit: 0, out: "<the previous branch's name>" },
    HEAD: { exit: 128, out: "fatal: 'HEAD' is not a valid branch name" },
    "ends.lock": { exit: 128, out: "fatal: 'ends.lock' is not a valid branch name" },
    "@{upstream}": { exit: 128, out: "fatal: '@{upstream}' is not a valid branch name" },
  },
  revListLeftRight: {
    args: ["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
    out: "1\t1",
    order: ["behind", "ahead"],
  },
  timingsMs: {
    commitWithTrivialHook: [207, 23, 19, 20, 19],
    pushToLocalBare: [50, 38, 35, 37, 36],
  },
};

const SERVER = "plugin:sample-plugin:flaky";
const failed = { name: SERVER, status: "failed", error: "Connection closed" };
const mcpFrames = {
  agent: "the installed default agent, 2.1.358, through the agent library 0.3.353",
  server: "a plugin's stdio server that exits 1 until a flag file exists",
  ownRetry:
    "two starts within 30 ms at the session's start, then none: no change in 6.6 s without a reconnect",
  oneSession: [
    {
      atMs: 124,
      frame: "ready",
      mcpServers: [{ name: SERVER, status: "failed", source: "plugin" }],
    },
    { atMs: 206, ask: "status", answer: [failed] },
    { atMs: 5219, ask: "status", note: "every second for 5 s, the same answer", answer: [failed] },
    {
      atMs: 6722,
      ask: "status",
      note: "1.5 s after the server can start, no reconnect",
      answer: [failed],
    },
    { atMs: 6783, ask: "reconnect", name: SERVER, answeredInMs: 60 },
    { atMs: 6784, ask: "status", answer: [{ name: SERVER, status: "connected" }] },
    {
      atMs: 6787,
      frame: "ready",
      note: "the second turn's frame carries the status of that moment",
      mcpServers: [{ name: SERVER, status: "connected", source: "plugin" }],
    },
  ],
  twoSessions: [
    {
      session: "A",
      atMs: 139,
      frame: "ready",
      mcpServers: [{ name: SERVER, status: "failed", source: "plugin" }],
    },
    {
      session: "B",
      atMs: 139,
      frame: "ready",
      mcpServers: [{ name: SERVER, status: "failed", source: "plugin" }],
    },
    { session: "A", atMs: 207, ask: "status", answer: [failed] },
    { session: "B", atMs: 207, ask: "status", answer: [failed] },
    { session: "A", atMs: 243, ask: "reconnect", name: SERVER },
    { session: "A", atMs: 243, ask: "status", answer: [{ name: SERVER, status: "connected" }] },
    { session: "B", atMs: 243, ask: "status", answer: [failed] },
    {
      session: "B",
      atMs: 3246,
      ask: "status",
      note: "3 s later, B was never reconnected",
      answer: [failed],
    },
  ],
};

const account = {
  library: "@agentclientprotocol/sdk 2.15.0 (2026-12-11), schema/v1/schema.json",
  stable: [
    "auth/status",
    "auth/status_update",
    "logout",
    "authenticate",
    "AuthMethod type terminal",
    "clientCapabilities.auth.terminal",
  ],
  initializeResponseAgentCapabilities: { auth: { status: {}, logout: {} } },
  clientCapabilities: { auth: { terminal: true } },
  authMethods: [
    {
      id: "sample-agent-login",
      name: "Sample sign-in",
      description: "Signs in through the sample service.",
    },
    {
      type: "terminal",
      id: "sample-terminal-login",
      name: "Sign in in a terminal",
      description: null,
      args: ["--sample-login"],
      env: { SAMPLE_LOGIN_MODE: "terminal" },
    },
  ],
  requests: {
    authStatus: { method: "auth/status", params: {} },
    logout: { method: "logout", params: {} },
  },
  answers: {
    authenticated: {
      state: "authenticated",
      accounts: [{ label: "Sample plan", description: "Sample account", active: true }],
    },
    unauthenticated: { state: "unauthenticated" },
    notRequired: { state: "not_required" },
    unknown: { state: "unknown" },
    future: { state: "_sample_future_state" },
    logout: {},
  },
  notification: {
    method: "auth/status_update",
    params: { state: "unauthenticated", accounts: [] },
  },
};

const ADDRESS = "https://example.invalid/oauth/authorize?<query>";
const loginLines = [
  "Opening browser to sign in…",
  "If the browser didn't open, visit:",
  ADDRESS,
  "Paste code here if prompted > ",
];
const accountCli = {
  "versions.json": {
    recognised: ["2.1.358"],
    commands: { login: ["auth", "login"], status: ["auth", "status"], logout: ["auth", "logout"] },
  },
  "help.json": {
    auth: [
      "login [options]   Sign in to your <service> account",
      "logout [options]  Log out from your <service> account",
      "status [options]  Show authentication status",
    ],
    login: [
      "--claudeai       Use the subscription (default)",
      "--console        Use the developer console (usage billing) instead of the subscription",
      "--email <email>  Fill in the email address on the login page",
      "--sso            Log in with SSO",
    ],
    status: ["--json      Output as JSON (default)", "--text      Output as plain text"],
  },
  "login-subscription.json": {
    args: ["auth", "login"],
    pty: false,
    browser: "BROWSER is run with the address",
    lines: loginLines,
    queryKeys: [
      "client_id",
      "code",
      "code_challenge",
      "code_challenge_method",
      "redirect_uri",
      "response_type",
      "scope",
      "state",
    ],
    waits: "for the browser's answer or a pasted code",
  },
  "login-console.json": {
    args: ["auth", "login", "--console"],
    pty: false,
    lines: loginLines,
    host: "the console's own host",
    queryKeys: [
      "client_id",
      "code",
      "code_challenge",
      "code_challenge_method",
      "redirect_uri",
      "response_type",
      "scope",
      "state",
    ],
  },
  "login-sso.json": {
    args: ["auth", "login", "--sso"],
    pty: false,
    lines: loginLines,
    queryKeys: [
      "client_id",
      "code",
      "code_challenge",
      "code_challenge_method",
      "login_method",
      "redirect_uri",
      "response_type",
      "scope",
      "state",
    ],
  },
  "status-signed-out.json": {
    args: ["auth", "status"],
    exit: 1,
    json: {
      loggedIn: false,
      authMethod: "none",
      apiProvider: "firstParty",
      analyticsDisabled: true,
      projectsDirectory: "/work/config/projects",
      configDirectory: "/work/config",
      loginExpiresAt: null,
      consoleProfileSignInOffered: true,
    },
    text: ["Not logged in. Run claude auth login to authenticate."],
  },
  "status-key.json": {
    args: ["auth", "status"],
    exit: 0,
    env: { ANTHROPIC_API_KEY: "FAKE_KEY_sample_0000" },
    json: {
      loggedIn: true,
      authMethod: "api_key",
      apiProvider: "firstParty",
      analyticsDisabled: true,
      projectsDirectory: "/work/config/projects",
      configDirectory: "/work/config",
      loginExpiresAt: null,
      consoleProfileSignInOffered: true,
      apiKeySource: "ANTHROPIC_API_KEY",
    },
  },
  "logout-signed-out.json": {
    args: ["auth", "logout"],
    exit: 0,
    lines: ["Successfully logged out from your <service> account."],
  },
  "session-not-signed-in.json": {
    frames: [
      { atMs: 166, type: "system", subtype: "init", apiKeySource: "none" },
      {
        atMs: 190,
        type: "assistant",
        error: "authentication_failed",
        text: "Not logged in · Please run /login",
      },
      {
        atMs: 193,
        type: "result",
        subtype: "success",
        is_error: true,
        result: "Not logged in · Please run /login",
      },
    ],
    modelRequests: 0,
    firstMessage: "kept in the session's transcript, never answered",
  },
};

write("git-failures.json", gitFailures);
write("mcp-frames.json", mcpFrames);
write("account.json", account);
for (const [name, value] of Object.entries(accountCli)) write(join("account", name), value);
