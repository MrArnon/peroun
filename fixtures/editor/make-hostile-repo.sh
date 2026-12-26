#!/bin/sh
# Usage: make-hostile-repo.sh <new-dir>
# A repository whose configuration runs a marker script from every hook git offers to a reader:
# core.fsmonitor, diff.external, a textconv driver, core.pager and a clean filter. Each marker
# appends its name to <new-dir>/../markers.log, so a safe reader leaves that file absent.
set -eu
repo=$1
mkdir -p "$repo"
repo=$(cd "$repo" && pwd)
log="$(dirname "$repo")/markers.log"
marker() {
  printf '#!/bin/sh\necho %s >> "%s"\ncat\n' "$1" "$log" > "$repo/../marker-$1.sh"
  chmod +x "$repo/../marker-$1.sh"
}
for m in fsmonitor external textconv pager clean; do marker "$m"; done
git -C "$repo" init -q -b main
git -C "$repo" config user.name fake-author
git -C "$repo" config user.email fake-author@example.invalid
printf 'fake-sample alpha\nbeta\n' > "$repo/beta.txt"
printf '*.txt diff=marker filter=marker\n' > "$repo/.gitattributes"
git -C "$repo" add beta.txt .gitattributes
git -C "$repo" commit -q -m "fake commit"
# Configured after the commit, so building the repository runs no marker.
git -C "$repo" config core.fsmonitor "$repo/../marker-fsmonitor.sh"
git -C "$repo" config diff.external "$repo/../marker-external.sh"
git -C "$repo" config diff.marker.textconv "$repo/../marker-textconv.sh"
git -C "$repo" config core.pager "$repo/../marker-pager.sh"
git -C "$repo" config filter.marker.clean "$repo/../marker-clean.sh"
printf 'fake-sample alpha\nbeta changed\n' > "$repo/beta.txt"
printf 'gamma\n' > "$repo/gamma.txt"
rm -f "$log"
