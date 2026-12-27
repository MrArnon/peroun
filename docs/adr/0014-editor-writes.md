# 0014: The core writes the files the editor saves

- Status: accepted
- Date: 2026-12-26
- See also: [ADR 0018](0018-agent-configuration-writes.md), the same safe writes for the agent's
  configuration files

## Context and problem

The editor changes files the viewer could only read. The webview shows text an agent wrote, so,
as for reading ([ADR 0013](0013-viewer-file-access.md)), it is not trusted with paths, and a
write is the riskier half: a write to the wrong file runs code (a hook, a build script) or
destroys work. A save also races everything else that writes the file: the agent, another
editor, a formatter. The rule that decides which files may be written, and how a write keeps
other people's changes, has to hold in the Rust core.

## Options considered

- **Let the webview write through the file system plugin, scoped to known folders.** A second
  policy to keep in step with the reading rule, checked on names, not on what a link resolves to,
  and with no way to check what is on disk before writing.
- **Write in place in the core** (truncate and write). A crash or a full disk halfway leaves a
  broken file, and the write goes through every hard link the file has.
- **Write a new file beside the target and rename it over the target, after checking a hash of
  what the editor loaded.** Chosen.

## Decision

1. **The write rule.** `editor_save(id, …)` writes only the file of an id the viewer's access
   rule granted, and only when, checked again at each save: the id's canonical path is still a
   regular file inside its root under its granted name; it lies inside a folder Peroun knows at
   the time of the save (`check_known` on its folder), or the core's own dialog picked it in this
   run; no component of the whole canonical path is `.git`, picked or not; it was not granted to
   read a language server's answer; its kind is still code, Markdown or HTML and its text decoded
   without loss. Every refusal is a fixed line without a path.
2. **The hash check.** The core keeps nothing between calls but the id. The editor sends the
   SHA-256 of the bytes it loaded; the core reads the file again, at most the text limit, and
   answers a conflict, with what the disk holds now or with nothing when the file is gone or past
   the limit, instead of writing. "Keep mine" saves with the disk's hash from that answer, so a
   change made after the conflict is caught too. The check runs once more after the new bytes are
   on disk and just before the rename; the few system calls left between that check and the
   rename are a known window.
3. **Atomic replace.** The bytes go to a new file `.peroun-<16 hex digits>.tmp` in the target's
   own folder, created exclusively (an existing name or a planted link fails and another name is
   tried), given the target's permission bits on Unix, flushed to disk, then renamed over the
   target; on Unix the folder is flushed too. Any failure removes the temporary file and leaves
   the target as it was. On Windows a rename refused because another program holds the file is
   tried again three times, 100 ms apart, then answers "The file is in use by another program". A
   file whose permissions are read-only answers "The file is read-only" before anything is
   written, since a rename in a writable folder would replace it without an error.
4. **Links.** The written path is the canonical one, so a symbolic link stays a link and its
   target is replaced. On Unix a file with more than one hard link is not saved: a rename would
   split it from its other names, and writing in place would write through names Peroun cannot
   check, one of which could lie under `.git` or outside every root.
5. **What a save keeps.** The encoding the file has now (UTF-8, UTF-8 with its BOM, UTF-16 LE or
   BE with theirs), the line ends the editor sends (LF or CRLF; a file with mixed ends is saved
   once its owner picks one), the final line end as the text has it, and the permission bits on
   Unix. Nothing else is changed.
6. **The webview never writes.** It holds an id and the hash it loaded; the path, the rule, the
   encoding and the rename stay in the core. A compare of unsaved text runs `git diff --no-index`
   on a copy in the app's own cache folder, outside every repository, so no repository's
   configuration runs.

## Consequences

- A script in the webview can write only files a known folder or the user's own pick made
  reachable, never a repository's `.git`, and never a file someone changed since it was loaded.
- A renamed file loses its extended attributes and access-control lists, and on Windows its
  hidden and system attributes; on Unix it takes the saving user's owner and group, so a
  group-writable file owned by someone else changes owner; on Windows a rename splits hard links,
  since the standard library gives no link count there (known limits).
- A file with several hard links, inside `.git`, outside every known folder or with damaged text
  opens read-only, with a line saying why.
- A save needs write permission on the file's folder as well as on the file.
