# Plan 2d: feedback after 0.4.0

User feedback from 2026-12-24, to be detailed task by task after the first public release (P7-T02).
Tasks are tracked in `docs/tasks/P2-T38` to `P2-T45`.

| Task | What the user asked | Agreed direction |
| --- | --- | --- |
| P2-T38 | Show model and effort before the first message, changeable | Mode, model and effort pills with real values when the session opens; "Use my Claude settings" reads the default mode from the user's settings file |
| P2-T39 | No "Default" labels; show the exact value | Pills show the effective value (for example "Medium", the real model name); "default" only in the tooltip; the same everywhere in the app |
| P2-T40 | Keep streaming | Find why text appears only when a message is complete, then restore live text and stream thinking |
| P2-T41 | Drag and drop sessions across splits | Drag tabs between panes and within a pane, drop markers, drop on an edge to split; keyboard alternative stays |
| P2-T42 | Token and context window bar, like the VS Code plugin | A slim bar under the composer: share of the context window used, tokens in the tooltip, gold near the limit; from SDK usage data, no extra requests |
| P2-T43 | Groups collapsed by default, configurable | Setting "Collapse repository groups by default", on; an opened group stays open |
| P2-T44 | "Hidden repositories" looks like information | A one-line hint when nothing is hidden; the list only when something is |
| P2-T45 | "(NO FOLDER)" group is strange | "Other sessions" group last and collapsed; sessions with no messages hidden from the list, still searchable |

Plan 3 (plugins, marketplaces, MCP): follow the layout of the VS Code plugin's panels (list with
status, switch and actions; details; add form), with Peroun's own code and look.
