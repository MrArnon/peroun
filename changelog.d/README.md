# Changelog fragments

Each user-visible change adds one file here, named `<short-name>.<kind>.md`, where `kind` is one
of `added`, `changed`, `fixed`, `removed` or `security`. The file holds one line per change,
written for users:

```text
changelog.d/session-search.added.md
- Search all sessions by title, prompt text or file name.
```

At release, `cargo xtask changelog <version>` moves the fragments into
[CHANGELOG.md](../CHANGELOG.md) and lists them for deletion.
