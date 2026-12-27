# 0018: Agent configuration writes

- Status: accepted
- Date: 2026-12-30

## Context and problem

Peroun writes the agent's configuration files: settings, instructions, memory, agents, commands,
skills and output styles, at the user, project and local levels. Earlier, writes to the agent's
files went only through the agent's own command-line tool, because that tool had commands for
plugins and servers and a direct write could race the agent. For the files this view edits the
tool has no command that writes a file: its interactive commands do it inside a session. These
files decide which code the agent runs at its next start and which prompts it skips, the webview
that edits them is not trusted ([ADR 0012](0012-mcp-secrets-and-consent-in-the-core.md),
[ADR 0013](0013-viewer-file-access.md), [ADR 0014](0014-editor-writes.md)), and the same files
can be opened from the file tree, a chat link or quick open as well as from the view.

## Options considered

- **The agent's tool.** It has no command for these files, so most of the view could not write.
- **A hidden session that edits the files.** It would start every hook and server the agent is
  configured with, which is what keeping the agent's own tool for plugins avoided, and its edits
  could not be reviewed byte for byte.
- **Direct writes by the core, through a write rule built on the editor's.** Chosen.

## Decision

1. **The core writes the files itself.** Every config write (a form's preview, an editor save of
   any config path, a new file, a delete, a restore) goes through one rule in the core, built on
   the editor's: the hash of the bytes read is checked again just before the write, a replace is
   atomic, line ends are kept, and a backup is taken first.
2. **The roots.** A write lands only on a canonical path, every link resolved, inside the agent's
   config directory, inside a `.claude/` folder at any depth of a folder Peroun knows at the time
   of the write, or exactly at a known folder's `CLAUDE.md` or `CLAUDE.local.md`. No component of
   the path is `.git`; a managed folder is never written, even inside a root; a path whose own
   form lies under a root while its canonical form does not is read-only ("edit it where it
   lives"). Folders Peroun makes are made one level at a time, each checked to be a plain folder.
3. **Previews of exact bytes.** A preview holds the exact bytes it showed, under an unguessable id,
   for ten minutes; the save writes those bytes after reading the file again and comparing its
   hash, and runs every check again on them.
4. **Code keys confirmed in the core, on every path.** Adding or changing a key that runs code or
   skips a prompt, or removing or loosening a guard, asks a native dialog with each change in
   full, secret-looking values included, "Cancel" first. The dialog's return value is the only
   consent; the webview's review never stands in. A message the dialog cannot show whole is
   refused. Turning a plugin on through the agent's tool asks the same question first.
5. **The skipping mode is never written.** A write that sets any permission-mode key, or an
   item's `permissionMode`, to the mode that skips every prompt is refused, on every path; a value
   already in a file and left alone is kept byte for byte.
6. **Config files are recognised by path.** Whether a file is a config file is decided by its
   canonical path and its shape, never by how it was opened, so a settings file or an instruction
   file saved from the file tree gets the same checks, confirmations and backup. A Markdown file
   whose folder names no kind opens read-only. A settings file holding a value the forms would
   mask never reaches the viewer or the editor as text.
7. **Backups outside the write roots.** Backups live in Peroun's data folder, ten per file and a
   byte cap for all, private to the owner, never inside the config directory or a known folder's
   `.claude/`; pruning never removes the backup just made. A restore is a preview like any other.
8. **Ids instead of paths.** The webview names config files by ids the core hands out, and only a
   known folder by path. A config tab's grant is rooted at the file itself, so nothing beside it
   opens from that tab.

## Consequences

- A script in the webview cannot make the agent run code or skip a prompt without the owner's
  answer in a system dialog, and cannot write outside the agent's folders.
- Some saves ask a dialog the owner did not expect (an added allow rule, a removed deny rule, all
  hooks turned back on, an unknown mode).
- A release of the agent that changes a key's shape makes Peroun refuse saves to that key until
  Peroun learns it; nothing is written wrong.
- A configuration kept in a dotfiles repository through links is edited at its target, from the
  file tree when that folder is known.
- A backup of a settings file holds its secret values in clear, as the file does; "Delete
  backups" removes them.
- Backups of a deleted file stay reachable through its id for the app's run, and afterwards only
  from the data folder.
