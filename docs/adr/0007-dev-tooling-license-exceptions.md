# 0007: License exceptions for development tooling

- Status: accepted
- Date: 2026-12-21

## Context and problem

[ADR 0004](0004-apache-2-and-license-allowlist.md) limits dependencies to an allowlist and requires
an ADR for any exception. The quality gate checks every installed npm package, including the ones
that only lint or test the code. Two of them carry permissive licenses that are not on the list:

| Package | Major version | License | Pulled in by |
| --- | --- | --- | --- |
| `argparse` | 3 | PSF-2.0 | `markdownlint-cli2` (through `js-yaml` and `markdown-it`) |
| `@csstools/color-helpers` | 5 | MIT-0 | `jsdom` (through `cssstyle`), the Vitest DOM environment |

Neither package is part of the app: they run only on a developer machine or a CI runner and are
never bundled or distributed. Dropping them means losing markdownlint or jsdom.

## Decision

- Development tooling that is never shipped in the app may use the packages above, each matched
  by package name, major version and exact license string. The list lives in
  `DEV_TOOLING_EXCEPTIONS` in `xtask/src/licenses.rs` and must match this record.
- A production dependency (anything `npm query .prod` reports) never qualifies for an exception;
  production licenses stay strictly on the allowlist. Rust dependencies have no exceptions.
- The list is re-checked on every dependency update: a new major version, a changed license string
  or a new off-list package fails the gate until this record (or a new one) is updated.
- `license-checker-rseidelsohn` was dropped in favour of xtask's own scan of `node_modules`, because
  its own dependencies added two more off-list (CC-BY-3.0) packages.

## Consequences

- markdownlint-cli2 and jsdom stay available.
- Each exception is visible in the `npm licenses` step output on every run.
- Any further exception needs a new ADR.
