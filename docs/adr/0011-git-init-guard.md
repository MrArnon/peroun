# 0011: Guard the git repository created for a working folder

- Status: accepted
- Date: 2026-12-23

## Context and problem

Settings → Sessions → "Create a git repository when a folder has none" is on by default. When a
session starts in a folder outside any git work tree, Peroun runs `git init` there first, so the
agent's changes can be reviewed and undone. This changes the user's folders without a prompt.
Run in the wrong place it would turn the home folder, a filesystem root or a system folder into
a repository, nest a repository inside someone else's tree, or be steered by the environment
into writing somewhere else.

## Options considered

- **Ask before every init.** Safe, but a dialog at every start in a new folder; the approved
  design runs it without asking.
- **Init wherever there is no repository.** Simple, and wrong for home, roots and system folders.
- **Init only after a fixed set of checks, and skip on any doubt.** Chosen.

## Decision

`agent::git_init_notice` decides, before the session starts, and `peroun_git::ensure_repo_guarded`
runs git.

1. **The host decides.** The webview's `initGit` flag can only turn the feature off; it defaults
   to off when the field is missing. Which folders are refused comes from the host's own lists.
2. **Refused folders and their ancestors.** The folder is never initialised when it is the home
   folder, a temporary root (the system temporary folder, `/tmp`, `/private/tmp`,
   `/private/var/folders`), a filesystem root, or an ancestor of any of them. Folders the New
   session filter drops (missing or under a temporary root) are refused too. Comparisons use
   canonical paths, component by component.
3. **System folders, their ancestors and their descendants.** Also refused: `/Applications`,
   `/System`, `/Library`, `/usr`, `/etc`, `/opt`, `/var`, `/bin`, `/sbin` and `/private` on Unix;
   on Windows `%WINDIR%`, `%ProgramFiles%`, `%ProgramFiles(x86)%`, `%ProgramData%` and
   `C:\Windows\Temp`.
4. **The home exemption.** A folder strictly inside the home folder is never refused by the
   system list, so homes that canonicalise under `/var` or `/opt` keep the feature. The home
   folder itself and its ancestors stay refused.
5. **No redirection.** git runs as an argument list, never through a shell. `GIT_DIR`,
   `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_COMMON_DIR`,
   `GIT_CEILING_DIRECTORIES`, `GIT_DISCOVERY_ACROSS_FILESYSTEM` and `GIT_NAMESPACE` are cleared,
   prompts are off and messages are in the C locale. `git init` gets `--` before the folder.
6. **Only a clean "outside a repository" leads to an init.** The work-tree probe
   (`git rev-parse --is-inside-work-tree`) must fail with git's own "not a git repository (or any"
   discovery message. Any other error, such as dubious ownership under `safe.directory` or a
   permission error, skips the folder, so no repository is nested inside a tree git could not
   read. An existing `.git` entry of any kind is never overwritten.
7. **Bounded time, and clean-up.** Each git call has five seconds. A timed-out init is killed
   and the `.git` it created is removed; one that existed before is never touched. A wait error
   counts as a failure, not a timeout.
8. **A real git only.** On macOS without the developer tools, `/usr/bin/git` is a stub that opens
   the system's install dialog. Once per app run, Peroun checks `xcode-select -p` and that the
   folder it names exists. Without them it looks for another `git` on the process PATH, skipping
   the stub and anything linked to it. When there is none, git is not run.
9. **What the user sees.** Refused folders are skipped silently. A created repository shows
   "Created a git repository in <folder>". A missing git or a failed command shows "Did not create
   a git repository in <folder>: <reason>", where the reason is a fixed phrase such as "git was
   not found" or "git init failed". Notices carry the folder the user chose and nothing else.

The user's git configuration decides the default branch. Nothing is added or committed.

## Consequences

- git init cannot reach the home folder, a root, a temporary folder or a system folder, and
  cannot be redirected by the environment.
- Folders in unusual places are skipped rather than guessed at; the user can still run
  `git init` there themselves.
- The home exemption trusts `HOME`. A `HOME` under `/usr` would allow its descendants; the user
  controls their own environment, so this is accepted.
- A start can wait up to ten seconds on a broken git setup (two calls). On macOS the first
  start of an app run can also wait up to five seconds for the `xcode-select -p` probe, so
  that start is bounded at fifteen seconds.
- Turning the setting off leaves every folder as it is.
