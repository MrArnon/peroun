# 0001: Record architecture decisions

- Status: accepted
- Date: 2026-12-21

## Context and problem

Decisions that are hard to reverse get lost in chat and commit history, and contributors (human or
AI) re-open them without knowing why they were made.

## Decision

Record each such decision as a numbered Markdown file in `docs/adr/`, using MADR. A record is
proposed in a pull request and accepted when merged. Superseded records stay, marked as such.

## Consequences

- New contributors can read why the project looks the way it does.
- Changing a recorded decision takes a new record, which slows casual reversals on purpose.
