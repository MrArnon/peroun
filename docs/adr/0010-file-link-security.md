# 0010: File links open documents and reveal everything else

- Status: accepted
- Date: 2026-12-23

## Context and problem

Chat turns file paths into links: tool rows, diff headers, and Markdown text that names an
existing file inside the session's folder, including `path:line`. A click should show the file.
But the text that names the path comes from the agent, and the agent can write files into the
folder. "Open with the default app" on a script, an installer, an app bundle, a shortcut or an
HTML page with scripts would run code the user never chose to run. A path in agent text could
also point outside the folder, through `..`, a symlink or an absolute path.

The webview runs agent text as inert nodes, but any capability given to the webview is
reachable by any script that ever runs in it. The rule has to hold in the Rust core.

## Options considered

- **Give the webview the opener plugin, scoped to the session folder.** A scope checks the path,
  not what opening it does, and it is a second policy to keep in step.
- **Open every linked file with its default app, refusing a list of dangerous types.** A deny
  list misses the next executable type, and the type a file opens as is decided by the OS, not
  by its name alone.
- **Open only an allowlist of document types, from paths the core resolved itself; reveal
  everything else in the file manager.** Chosen.

## Decision

1. **No opener in the webview.** The webview has no opener or shell capability, and
   `tauri-plugin-opener` is not registered as a plugin. Opening and revealing go through Peroun's
   own commands (`open_path`, `reveal_path`), which call the opener crate from Rust.
2. **A registry of resolved paths.** `resolve_path` links a path only when its folder is a live
   session's folder and the path, after resolving symlinks and `..`, exists inside it
   (`links::resolve_inside`). It returns the canonical path and records it with the canonical
   root in `ResolvedPaths`, a bounded set kept for this app run. `open_path` and `reveal_path`
   accept only a path from that set.
3. **A second check at click time.** Each click canonicalises the path again and refuses it
   unless it is still inside its recorded root (`ResolvedPaths::check`). A file swapped for a
   symlink to somewhere else after it was linked is refused.
4. **Open only documents.** `links::open_action` opens a file only when its extension is on the
   allowlist: text, data and configuration formats, source files that no OS runs when opened,
   images, PDF and office documents without macros. Every other file is revealed: no extension,
   scripts, installers, app bundles, shortcuts and location files, and HTML, XHTML, SVG, MHT and
   web archives, which can carry scripts.
5. **Revealed whatever the name.** A file is revealed, even with an allowlisted extension, when
   it is a directory, has an execute bit (Unix), or redirects what opening it does:
   - a macOS Finder alias, found by the bookmark header at the start of the file or the alias
     flag in its `com.apple.FinderInfo` attribute;
   - a file with a `com.apple.LaunchServices.OpenWith` attribute, which binds it to an app of its
     own choosing, possibly one inside the folder. The check fails closed: only a clean "no such
     attribute" lets the file open. Any error reading it, such as a privacy refusal or a volume
     without extended attributes, means reveal, because Launch Services may read what Peroun
     cannot.
6. **Windows alternate data streams.** On Windows a resolved path with a `:` after its drive or
   `\\?\` prefix names a stream, not a file, and is never linked or opened
   (`links::names_a_stream`).
7. **Fixed error text.** Refusals say "not a path shown in this session", "outside the session
   folder" or "not found", and failures "could not open the file" or "could not show the item in
   its folder". No error and no log line carries path text.

When the code viewer arrives (Plans 4 and 5), the same links open the file inside Peroun. The
registry and the click-time check stay; the viewer replaces only the external open.

## Consequences

- A click never executes anything the allowlist does not name, and never reaches a file outside
  the session folder. Some harmless files are revealed instead of opened until the viewer lands.
- Paths in agent text are only candidates. Nothing the agent writes can add a path to the
  registry without the core resolving it first.

Known limits:

- **Time of check to time of use.** The path is checked again at click time, but the opener
  runs a moment later. A process that swaps the file in that window can still change what
  opens. Peroun does not lock the file.
- **UNC symlinks on Windows.** A symlink in the folder that points at a network share resolves
  outside the folder and is refused. Canonicalising it can still contact the share, which may
  send the user's NTLM credentials there. Planting such a link needs symlink rights (Developer
  Mode or an elevated process) and git's symlink support turned on.
- **Content sniffing on Linux.** `xdg-open` may choose a handler by content, not by extension.
  Executable content still needs the execute bit, which is checked, and GNOME and KDE refuse
  untrusted `.desktop` launchers. A document handler that runs scripts in its own format, such
  as a PDF reader, behaves as it would on a double-click in the file manager.
