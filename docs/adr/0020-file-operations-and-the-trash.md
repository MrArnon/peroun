# 0020: File operations and the Trash

- Status: accepted
- Date: 2026-12-30

## Context and problem

The file tree creates, renames, moves and deletes files and folders, and the editor saves a file
under another name. The page that asks for these is not trusted
([ADR 0013](0013-viewer-file-access.md), [ADR 0014](0014-editor-writes.md)): a path it sends may
lead out of the known folder through `..` or a link, into a `.git` folder, onto an agent
configuration file, or onto a file that is already there. A plain rename replaces its target on
every system, a delete cannot be undone, and a folder can hold a nested repository or the folder
an agent session works in.

## Options considered

- **Deleting outright after a question.** Nothing brings the item back.
- **Peroun's own trash folder.** It would hold copies the system's file manager does not know.
- **The system's Trash, through the `trash` crate, after a native question.** Chosen.
- **Renames by the system's rename.** It replaces a file at the target without a word.
- **No-replace renames, with a fallback only where it cannot replace anything.** Chosen.

## Decision

1. **The core checks every path itself.** The page names a known folder and paths relative to it.
   Each segment is refused when it is empty, `.`, `..` or `.git` in any case; the parent is
   resolved after links and must still lie inside the known folder and outside any `.git`; the
   final name is never resolved, and the act runs on the canonical parent joined with it. The
   configuration-file route and the `.git` check run on the given path and on the resolved one.
2. **New names follow fixed rules:** 1 to 255 bytes, no separator, control or invisible format
   character, not `.git`; on Windows also none of `<>:"|?*`, no trailing dot or space, and no
   device name such as `CON` or `com1.txt`.
3. **What stays:** the known folder itself, a known folder, an open session's folder, an ancestor
   of either, and a folder holding a nested repository (a `.git` at its top or among the first
   10,000 items, links not followed) are never moved or deleted.
4. **Renames never replace.** Linux uses `renameat2` with `RENAME_NOREPLACE`; macOS the
   temporary-file crate's no-replace rename, which calls `renamex_np` with `RENAME_EXCL`. Where a
   file system refuses the flag, a regular file is linked under its new name without following a
   link and its old name removed; a link or a folder is refused. A case-only rename goes through
   `.peroun-<16 hex>.tmp` in the same folder. On Windows a regular file is held open for removal,
   linked under its new name (the link call never replaces a name) and its old name removed, the
   new link removed again if that fails; a file system without hard links refuses the rename. A
   folder or a link on Windows is checked and then renamed, because the call that refuses to
   replace needs code the crate rules forbid.
5. **Deletes go to the system's Trash** after the core's own question, "Cancel" first, which names
   the item and, for a folder, its item count. On macOS the crate uses the system library's file
   manager call, never a script of the file manager app; on Windows each call runs on a thread of
   its own. A link goes to the Trash as the link; where the system cannot do that the delete is
   refused. A system with no Trash for the item refuses too: Peroun never deletes outright.
6. **Save As** writes where the core's own save dialog answers. The dialog asks before an existing
   file is chosen; the core refuses a folder, a `.git` path, a configuration file and a file open
   with unsaved text, creates a new file without replacing anything and replaces an existing one
   by the editor's atomic save, checked against the bytes read just before. The new file is
   granted as a known file inside a known folder, else as a picked file.

## Consequences

- Moved items can be put back from the Trash on Linux and Windows; on macOS the file manager's
  "Put Back" does not know them, and the owner drags them back.
- On Windows a file made at a folder's or a link's target between the check and the rename is
  replaced; it needs another program of the same user, and the release notes it. A file there is
  never replaced. A program that opens the file without sharing its removal fails while Peroun
  holds it, for the moment of the rename.
- On Linux a file system that refuses the no-replace flag cannot rename a link or a folder from
  Peroun. On macOS the temporary-file crate falls back on its own: there a link is renamed by a
  hard link of the link, a folder answers "could not be changed", and a failed removal of the old
  name can leave both names. This is a known limit until the no-replace call can be made here.
- A parent swapped for a link between the check and the act is a same-user risk this accepts.
