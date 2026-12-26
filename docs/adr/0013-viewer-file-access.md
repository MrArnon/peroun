# 0013: The viewer reads files by id, inside a root the core chose

- Status: accepted
- Date: 2026-12-26

## Context and problem

The viewers show files inside Peroun: the files an agent wrote or read, files in a known
repository, and files the user picks. The paths come from the webview, and the webview shows
text the agent wrote. A script that ever ran in it could ask for any path the app can read, so
the webview is not trusted with paths. The rule has to hold in the Rust core, on the same footing
as file links ([ADR 0010](0010-file-link-security.md)) and the Changes view.

## Options considered

- **Give the webview the file system plugin, scoped to known folders.** A scope is a second
  policy to keep in step, and it checks names, not what a symlink or `..` resolves to.
- **Serve files from a custom URL scheme or the asset protocol.** A URL any script can request
  needs the same checks, plus a server surface of its own.
- **One command admits a path and hands out an opaque id; every read names the id.** Chosen.

## Decision

1. **Three sources.** `viewer_open(path)` admits a path only when its canonical form (`..` and
   symlinks resolved) is a regular file, not a directory, FIFO, socket, device or Windows stream
   name, and one of these holds:
   - the core resolved it for a chat link (`ResolvedPaths::check_with_root`); its root is the
     session folder the link was resolved in;
   - it lies inside a folder Peroun knows, a known repository or an open session's folder
     (`check_known`); its root is that folder;
   - the core granted it in this run: its own file dialog picked it (root: the file's folder), or
     a relative open below reached it (root: the root it was reached from).
2. **Opaque ids with roots.** The answer carries a random 128-bit id that maps to the canonical
   path and its root. Reads name the id, never a path. At most 256 ids are open, the least
   recently used dropped first, and 4,096 grants are kept, the oldest dropped first. Closing an
   id keeps its grant.
3. **Relative resources stay inside the root.** `viewer_open_relative(id, rel)` joins a relative
   path to the folder of the id's file and admits the result only when it is a regular file
   inside the id's root after `..` and symlinks are resolved. Absolute paths, drives, roots and
   NUL are refused. The result is granted with the same root, so it can open in its own tab.
4. **Every read checks again.** Each read, stat, open and reveal canonicalises the id's path
   again and refuses it unless the result is the same path, still a regular file inside its
   root. A file swapped for a symlink out of the root is refused; a new file renamed over the old
   one (an atomic save) keeps working. Reads follow fixed limits per kind.
5. **No listing.** Nothing in the viewers lists a folder. A file is read only when asked for by
   name.
6. **Fixed error text.** Refusals say "Peroun cannot open this file here", "The file could not be
   read", "The file was moved or deleted" or "Too large to show here". No error carries a path.
7. **Opening elsewhere uses the link rule.** "Open in default app" opens documents and only shows
   executables, aliases and folders in their folder, as `open_action` decides for links.

## Consequences

- A script in the webview can read only files a link, a known folder or the user's own pick
  already made reachable, and only through ids the core issued.
- A file outside every known folder needs File → Open File… first.
- A file git ignores opens when it is asked for by name, as an editor would; nothing lists
  ignored files, but a secret file opened by mistake shows on screen.
- Grants and ids last for this app run only; viewer tabs are not restored after a restart.

Known limits:

- **Time of check to time of use.** The path is checked before each read, and the read follows a
  moment later. A process that swaps the file in that window can change what is read, though not
  where its id points next time. A read opens only a regular file and, on Unix, does not wait
  on the open, so a file swapped for a FIFO is refused at once instead of holding a thread.
- **Hard links.** A hard link inside a root to a file outside it reads as a file inside the root.
  Making one needs write access to both places.
