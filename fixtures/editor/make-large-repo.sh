#!/bin/sh
# Usage: make-large-repo.sh <new-dir> [count]
# A repository of <count> (default 100000) small committed files in 100 folders. Every 50th file
# holds "fake-needle"; a few files are changed, staged, untracked and ignored afterwards. Made in
# /tmp by the checks that need it, never committed.
set -eu
repo=$1
count=${2:-100000}
mkdir -p "$repo"
git -C "$repo" init -q -b main
git -C "$repo" config user.name fake-author
git -C "$repo" config user.email fake-author@example.invalid
awk -v n="$count" -v root="$repo" 'BEGIN {
  for (d = 0; d < 100; d++) system("mkdir -p " root "/d" d)
  for (i = 0; i < n; i++) {
    f = root "/d" (i % 100) "/f" i ".txt"
    if (i % 50 == 0) print "line one\nfake-needle " i "\nline three" > f
    else print "line one\nfiller " i "\nline three" > f
    close(f)
  }
}'
printf 'ignored/\n*.log\n' > "$repo/.gitignore"
git -C "$repo" add -A
git -C "$repo" commit -q -m "fake commit"
printf 'changed\n' >> "$repo/d1/f1.txt"
printf 'staged\n' >> "$repo/d2/f2.txt"
git -C "$repo" add d2/f2.txt
mkdir -p "$repo/ignored" "$repo/new"
printf 'x\n' > "$repo/ignored/a.txt"
printf 'x\n' > "$repo/run.log"
printf 'fake-needle untracked\n' > "$repo/new/u.txt"
