---
id: P10-T21
title: "Housekeeping"
plan: plan-10-release-1-1
status: done
depends_on: [P10-S1]
test_commit: null
feat_commit: 53b7ca8372e5be07a2e7b538dc83d22a292018b5
---

# P10-T21: Housekeeping

The controller runs it; it has no blind tests. Spec: Goal 20, Section 19, Decisions 46 to 48. The
local part runs right after P10-S1, before the lanes build (it frees their disk); the remote part
runs inside P10-T19, after the dry run. Already done on 2026-12-29: the 134 test-session folders
(126 end-to-end, 8 probe) moved from the agent's history to the Trash; nothing else of that history
is touched.

## Keep

- `main`, every tag, and **every `release/*` branch**, local and remote: the repository's ruleset
  "Protect main and release branches" covers the default branch and `refs/heads/release/**/*`
  (no deletion, no force push, a pull request rule); nothing here asks to change it.
- Open work: `lane/p5b-design`, `lane/p6b-design` and their worktrees until their plans run; Plan
  10's branches (`lane/p10-*`) until merged.
- Any branch not merged into `main` whose content is recorded nowhere else: listed in the record
  with its tip commit, never deleted.
- `/tmp/peroun-briefs` (the plans' ledgers and reports), the gate's images and caches.

## Local part (after P10-S1)

- [ ] Inventory before, counts and sizes only: local branches by prefix, remote heads by prefix,
  tags, worktrees with sizes, `~/Projects/peroun/target`, Peroun's items under `/tmp` with their
  size, Docker volumes and images with sizes.
- [ ] Every worktree whose branch is merged into `main` (`git branch --merged main`) and is not
  kept above: `cargo clean` inside it, then `git worktree remove` (never `--force` over unmerged
  changes; a worktree with changes is listed instead). Then `git worktree prune`.
- [ ] Every local branch merged into `main` and not kept: `git branch -d`; a branch whose every
  commit `git cherry main <branch>` reports as already in `main` (no `+`): `git branch -D`; record
  each deleted branch's name and tip in the notes (spec, Amendments from the design review, A51).
  Any other unmerged branch is listed with its tip.
- [ ] `~/Projects/peroun/target`: remove `debug/incremental`, `release/incremental` and the
  profiles no gate uses (read from `xtask/src/check.rs` and the CI workflow); keep the rest.
- [ ] `/tmp`: remove `/tmp/peroun*` (but every `/tmp/peroun-briefs*` and any path
  `git worktree list`
  names; A52), `/tmp/p9-*`, `/tmp/p4b*` and
  Peroun's logs older than Plan 10's start, and nothing a running process holds open.
- [ ] Docker: remove the Plan 4b preview image when no file in the repository names it (`git
  grep` its name); keep `peroun-linux`, `peroun-windows-check` and the build volume (P10-T02 caps
  it).
- [ ] Inventory after; both inventories and the kept list go to the notes for P10-T19's record.

## Remote part (inside P10-T19, after the dry run)

- [ ] Delete the remote `ci/*` branches whose runs finished and whose tip is an ancestor of `main`
  or of a kept branch, or equal to a local branch that stays (A50), and every `release-dry/*`
  branch, each by its full ref (`git push origin --delete refs/heads/<name>`); list the other
  `ci/*` branches; never a `release/*` branch, never `main`, never a tag. Runs are read through the
  REST API, at most one poll every 2 minutes.
- [ ] The dependency pull requests: for each, the reason it is stale (or that it fits the licence
  rules and could merge) written into the record as an owner step, since closing one needs an
  authenticated call the controller does not have; their branches stay while the pull requests are
  open.
- [ ] `docs/publishing.md` gains a CI branch section (it has none today; the practice is in
  `docs/specs/2026-12-29-packaging.md`): push `ci/<name>`, watch the run, then delete the branch by
  its full ref once the run has ended, so they stop piling up.
- [ ] The inventory after, in `docs/verification/plan-10.md`'s "Housekeeping" section: counts and
  sizes before and after, the kept unmerged branches, the owner's steps. No branch content.
