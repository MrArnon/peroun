# 0004: Apache-2.0 and a dependency license allowlist

- Status: accepted
- Date: 2026-12-21

## Context and problem

Peroun should be open source, usable by companies, and free of copyleft obligations. Several
projects in the same space are AGPL-3.0 or GPL-3.0; copying from them would change Peroun's
license.

## Decision

- Peroun is licensed under Apache-2.0, with a NOTICE file. Contributors sign off commits under
  the Developer Certificate of Origin; there is no CLA.
- Dependencies and copied code must use an allowlisted license: MIT, Apache-2.0 (with or without
  LLVM exception), BSD-2-Clause, BSD-3-Clause, ISC, 0BSD, Zlib, Unicode-3.0, Unicode-DFS-2016,
  CC0-1.0, Unlicense, BlueOak-1.0.0, BSL-1.0, MPL-2.0 (unmodified dependency only).
- `cargo deny` and an npm license check enforce the list in the quality gate.
- Copyleft projects (for example opcode, AGPL-3.0; Zed, GPL-3.0) are not read or copied from.
- Named exception: `@anthropic-ai/claude-agent-sdk`, distributed under Anthropic's terms, used as
  an unmodified runtime dependency of the agent sidecar.

## Consequences

- Some useful libraries are unavailable; alternatives or own code are needed.
- Any further exception needs a new ADR.
