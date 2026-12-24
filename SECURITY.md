# Security policy

## Reporting a vulnerability

Please report security problems privately, with GitHub's **Report a vulnerability** button
(private security advisories) on the
[repository's Security tab](https://github.com/MrArnon/peroun/security). If that is not possible,
contact the maintainer listed in [GOVERNANCE.md](GOVERNANCE.md).

Include what you found, how to reproduce it, and the impact you expect. Do not include real session
transcripts, personal data or secrets; describe them instead. You will get an acknowledgement
within 7 days and a plan within 30 days.

## Supported versions

Only the latest 0.x release receives fixes while Peroun is pre-1.0.

## Scope

Areas where a problem matters most:

- secrets: connection-profile keys stored in the OS keychain and handed to agents;
- the agent sidecar and anything that decides which provider or endpoint a session talks to;
- permission prompts and hooks that an agent must not bypass;
- file viewers that render untrusted documents (HTML, PDF, Office files, notebooks);
- local data: the session index and transcripts on disk.

Peroun makes no network calls of its own and collects no telemetry. Traffic to AI providers goes
through the agent a session runs; reports showing otherwise are in scope.
