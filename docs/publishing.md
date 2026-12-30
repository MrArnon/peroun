# Publishing a release

How a Peroun release reaches GitHub and the package managers. Builds are unsigned and use only
free services: GitHub Actions, GitHub Releases and the owner's own tap and bucket repositories.

## Repository settings

Paste these into the repository's About box (Settings, or the gear next to About):

Description (294 characters, the limit is 350):

```text
Run a fleet of AI agents and models from one fast desktop window. Every session from every project in one place, searchable and resumable; several side by side, each in its own git worktree; a nudge the moment one needs you. Local first, no telemetry, written in Rust. macOS, Windows and Linux.
```

Website: `https://github.com/MrArnon/peroun/releases/latest`

Topics: `ai`, `ai-agents`, `llm`, `agents`, `multi-agent`, `ai-tools`, `rust`, `desktop-app`,
`developer-tools`, `productivity`, `cross-platform`, `local-first`, `session-manager`,
`git-worktree`

Or with the GitHub CLI:

```sh
gh repo edit MrArnon/peroun \
  --description "Run a fleet of AI agents and models from one fast desktop window. Every session from every project in one place, searchable and resumable; several side by side, each in its own git worktree; a nudge the moment one needs you. Local first, no telemetry, written in Rust. macOS, Windows and Linux." \
  --homepage https://github.com/MrArnon/peroun/releases/latest \
  --add-topic ai,ai-agents,llm,agents,multi-agent,ai-tools,rust \
  --add-topic desktop-app,developer-tools,productivity,cross-platform \
  --add-topic local-first,session-manager,git-worktree
```

Turn on private vulnerability reporting (Settings → Code security) so that
[SECURITY.md](../SECURITY.md) works.

## Cutting a release

1. Assemble the changelog and bump the version everywhere the previous release did:
   `cargo xtask changelog <version>`, the `version` fields of `app/src-tauri/tauri.conf.json`,
   and the crate and package manifests. The README's download links and install commands stay on
   the previous release until the owner merges (step 6).
2. Run `cargo xtask check`, `cargo xtask linux` and `cargo xtask windows-check`, then commit
   `chore(<scope>): release <version>`.
3. Dry run, before anything is tagged: push the commit to a `release-dry/` branch,
   `git push origin HEAD:refs/heads/release-dry/<v>`. The release workflow builds every row and
   checks its file names, but uploads and publishes nothing. Follow it on the run's page, or
   without a token through
   `https://api.github.com/repos/MrArnon/peroun/actions/runs?branch=release-dry/<v>` and the
   run's `jobs_url`, at most one request every 2 minutes; each job's file names and sizes are its
   annotations (`https://api.github.com/repos/MrArnon/peroun/check-runs/<job id>/annotations`).
   Every build row green and the publishing job skipped is a pass; then delete the branch by its
   full ref (`git push origin --delete refs/heads/release-dry/<v>`).
4. Push the release commit to its release branch, once, never forced:
   `git push origin HEAD:refs/heads/release/<v>`. The repository's ruleset keeps every
   `release/` branch (no deletion, no force push). Then tag that commit and push the tag:
   `git tag -a v<version> -m v<version> && git push origin v<version>`. Nothing is pushed to
   `main`.
5. The [release workflow](../.github/workflows/release.yml) builds every bundle, checks that the
   tag matches the app version, writes `SHA256SUMS`, attests the build provenance of every file,
   and publishes the release "Peroun <version>" with the notes from CHANGELOG.md, every bundle
   and `SHA256SUMS`. A tag that is not on `main` is published as a pre-release, not the latest,
   so `releases/latest`, the README's download links, the tap and the bucket stay on the previous
   release.
6. The owner tries the pre-release, then merges `release/<v>` into `main` by a fast-forward or a
   merge commit, never a squash or a rebase. The latest-release job then marks it latest (below),
   and one commit moves the tap, the bucket and the README's download links and install commands
   to the new version ([Homebrew tap and Scoop bucket](#homebrew-tap-and-scoop-bucket)).

If a build row gets no hosted runner, or the attestation or a publishing step fails on the tag,
wait until `SHA256SUMS` on the release's download address answers 404 (no release was made), then
delete the tag (`git push origin :refs/tags/v<v>` and `git tag -d v<v>`) and push it again on the
same commit; never move the tag to another commit or touch the release branch. A fix after the
push is a new commit fast-forwarded to `release/<v>`, never forced, and the tag is made again on
it only while no release is published; after a published release, the fix is the next patch
version.

### The latest release

A tag off `main` is published as a pre-release, never the latest, so the download links stay
put. The [latest-release workflow](../.github/workflows/latest.yml) marks it latest once its tag
is on `main`; there is no hand step. It runs on every push to `main` and to `release/**`, and the
release workflow starts it after publishing. Its one job runs `cargo xtask mark-latest` over the
published releases, the current latest, the tags on `origin/main` and the version at the head of
`main`'s changelog, and marks the newest published pre-release whose `vX.Y.Z` tag is on `main`,
only when its version is greater than the current latest's. It never touches a draft, a tag off
`main` or an older release, and never demotes one.

Merge a release branch into `main` by a fast-forward or a merge commit, never a squash or a
rebase: a squashed or rebased tag is not on `main`, so the job marks nothing and prints a warning
naming the pre-release.

## CI branches

To run the CI workflow on work that is not on `main` (the Windows-only tests, for example), push
it to a `ci/` branch: `git push origin HEAD:refs/heads/ci/<name>`. Follow the run on its page, or
without a token through `https://api.github.com/repos/MrArnon/peroun/actions/runs?branch=ci/<name>`,
at most one request every 2 minutes. Once the run has ended, delete the branch by its full ref,
`git push origin --delete refs/heads/ci/<name>`, so they do not pile up. Never delete a
`release/` branch (the repository's ruleset keeps them), `main` or a tag this way.

## Release files

| File | System |
| --- | --- |
| `Peroun_<v>_aarch64.dmg`, `Peroun_<v>_x64.dmg` | macOS, Apple silicon and Intel |
| `Peroun_<v>_x64_en-US.msi`, `Peroun_<v>_x64-setup.exe` | Windows installers |
| `Peroun_<v>_x64-portable.zip` | Windows, unpacked app for Scoop |
| `Peroun_<v>_amd64.deb`, `Peroun-<v>-1.x86_64.rpm`, `Peroun_<v>_amd64.AppImage` | Linux x64 |
| `Peroun_<v>_arm64.deb`, `Peroun-<v>-1.aarch64.rpm`, `Peroun_<v>_aarch64.AppImage` | Linux arm64 |
| `SHA256SUMS` | Checksums of all of the above |

## Checking a download

Each release file has a build provenance attestation. With the GitHub CLI,
`gh attestation verify <file> --repo MrArnon/peroun` shows which run of the release workflow
built it, from which commit. Without it, download `SHA256SUMS` beside the files and run
`sha256sum -c SHA256SUMS --ignore-missing`.

## Homebrew tap and Scoop bucket

After the release workflow has finished, fill the manifests from the release checksums:

```sh
v=0.10.0
curl -fsSL --create-dirs -o "/tmp/peroun-$v/SHA256SUMS" "https://github.com/MrArnon/peroun/releases/download/v$v/SHA256SUMS"
cargo xtask packages "$v" "/tmp/peroun-$v/SHA256SUMS"
```

This writes `target/packages/homebrew-tap/Casks/peroun.rb` and
`target/packages/scoop-bucket/bucket/peroun.json`. The first time, the owner creates the two
public repositories:

```sh
gh repo create MrArnon/homebrew-tap --public --description "Homebrew tap for Peroun"
gh repo create MrArnon/scoop-bucket --public --description "Scoop bucket for Peroun"
```

Then, for each release:

```sh
git clone https://github.com/MrArnon/homebrew-tap /tmp/homebrew-tap
mkdir -p /tmp/homebrew-tap/Casks
cp target/packages/homebrew-tap/Casks/peroun.rb /tmp/homebrew-tap/Casks/
git -C /tmp/homebrew-tap add Casks/peroun.rb
git -C /tmp/homebrew-tap commit -m "peroun $v"
git -C /tmp/homebrew-tap push

git clone https://github.com/MrArnon/scoop-bucket /tmp/scoop-bucket
mkdir -p /tmp/scoop-bucket/bucket
cp target/packages/scoop-bucket/bucket/peroun.json /tmp/scoop-bucket/bucket/
git -C /tmp/scoop-bucket add bucket/peroun.json
git -C /tmp/scoop-bucket commit -m "peroun $v"
git -C /tmp/scoop-bucket push
```

Check them on a Mac with
`brew tap mrarnon/tap && brew trust mrarnon/tap && brew install --cask peroun`, and
`scoop bucket add peroun https://github.com/MrArnon/scoop-bucket` then `scoop install peroun`
on Windows.

## winget (owner-run)

`cargo xtask packages` also writes a winget manifest under
`target/packages/winget/manifests/p/Peroun/Peroun/<version>/`. The owner submits it from their
own account. Copy the folder into a fork of `microsoft/winget-pkgs` that holds only Peroun's
path (later versions first bring the fork up to date with `gh repo sync`):

```sh
v=0.10.0
gh release download "v$v" --repo MrArnon/peroun --pattern SHA256SUMS --dir "/tmp/peroun-$v"
cargo xtask packages "$v" "/tmp/peroun-$v/SHA256SUMS"
gh repo fork microsoft/winget-pkgs --clone=false
gh repo sync MrArnon/winget-pkgs
git clone --depth 1 --filter=blob:none --sparse https://github.com/MrArnon/winget-pkgs /tmp/winget-pkgs
git -C /tmp/winget-pkgs sparse-checkout set manifests/p/Peroun
git -C /tmp/winget-pkgs switch -c "peroun-$v"
mkdir -p /tmp/winget-pkgs/manifests/p/Peroun/Peroun
cp -R "target/packages/winget/manifests/p/Peroun/Peroun/$v" /tmp/winget-pkgs/manifests/p/Peroun/Peroun/
```

Then, on a Windows machine, with `<folder>` the copied version folder:

```powershell
winget validate --manifest <folder>
winget settings --enable LocalManifestFiles
winget install --manifest <folder>
```

`winget settings --enable LocalManifestFiles` needs an administrator shell. Once the install
works, commit, push to the fork and open the pull request:

```sh
git -C /tmp/winget-pkgs add "manifests/p/Peroun/Peroun/$v"
git -C /tmp/winget-pkgs commit -m "New package: Peroun.Peroun version $v"
git -C /tmp/winget-pkgs push -u origin "peroun-$v"
gh pr create --repo microsoft/winget-pkgs --head "MrArnon:peroun-$v" \
  --title "New package: Peroun.Peroun version $v" \
  --body "Peroun $v from https://github.com/MrArnon/peroun/releases/tag/v$v"
```

Later versions use the title "New version: Peroun.Peroun version $v" for the commit and the pull
request. The winget maintainers review the pull request before `winget install Peroun.Peroun`
works.

## apt repository (owner-run)

A flat apt repository whose files are the assets of a release tagged `apt` in this repository;
each `Packages` entry points at the `.deb` on its own version's release. Users add
[packaging/apt/peroun.sources](../packaging/apt/peroun.sources). Only the newest version is
listed. Once, make a signing key and the `apt` release:

```sh
gpg --quick-generate-key "Peroun releases <max.polyakov.vrn@gmail.com>" ed25519 sign 2y
gh release create apt --repo MrArnon/peroun --title "apt repository" --notes "Package indexes for apt; not a release. See the README." --prerelease --latest=false
```

Per release, write the indexes, sign them and upload them:

```sh
v=0.10.0
gh release download "v$v" --repo MrArnon/peroun --pattern '*.deb' --dir "/tmp/peroun-$v"
cargo xtask apt-repo "$v" "/tmp/peroun-$v" target/apt
gpg --armor --export "Peroun releases" > target/apt/peroun.asc
gpg --yes --local-user "Peroun releases" --clearsign -o target/apt/InRelease target/apt/Release
gpg --yes --local-user "Peroun releases" --armor --detach-sign -o target/apt/Release.gpg target/apt/Release
gh release upload apt --repo MrArnon/peroun --clobber target/apt/Packages \
  target/apt/Packages.gz target/apt/Release target/apt/InRelease target/apt/Release.gpg \
  target/apt/peroun.asc
```

The key expires two years after it was made (`gpg --list-keys "Peroun releases"` shows the date).
A month before, extend it, export it again and upload it; then say in the release notes that apt
users fetch `peroun.asc` into `/etc/apt/keyrings` again (as the apt instructions do), since
their copy still carries the old date and `apt update` fails once it passes:

```sh
key=$(gpg --list-keys --with-colons "Peroun releases" | awk -F: '/^fpr/ { print $10; exit }')
gpg --quick-set-expire "$key" 2y
gpg --armor --export "Peroun releases" > target/apt/peroun.asc
gh release upload apt --repo MrArnon/peroun --clobber target/apt/peroun.asc
```

Then check it in a throwaway container (headless; it installs nothing on the machine itself):

```sh
docker run --rm debian:bookworm-slim sh -ec '
  apt-get update && apt-get install -y --no-install-recommends ca-certificates curl
  install -d /etc/apt/keyrings
  curl -fsSL https://github.com/MrArnon/peroun/releases/download/apt/peroun.asc -o /etc/apt/keyrings/peroun.asc
  curl -fsSL https://raw.githubusercontent.com/MrArnon/peroun/main/packaging/apt/peroun.sources -o /etc/apt/sources.list.d/peroun.sources
  apt-get update && apt-get install -y peroun && dpkg -s peroun | grep "^Version"'
```

Once it prints the version, add these lines to the README under Linux:

```sh
sudo install -d /etc/apt/keyrings
sudo curl -fsSL https://github.com/MrArnon/peroun/releases/download/apt/peroun.asc -o /etc/apt/keyrings/peroun.asc
sudo curl -fsSL https://raw.githubusercontent.com/MrArnon/peroun/main/packaging/apt/peroun.sources -o /etc/apt/sources.list.d/peroun.sources
sudo apt update && sudo apt install peroun
```

## The main cask repository, once signed

Not before notarization works: the main cask repository takes only casks that pass the macOS
first-launch check. Then submit the tap's cask without its `caveats` block as
`Casks/p/peroun.rb` in a fork of `Homebrew/homebrew-cask`:

```sh
v=0.10.0
cask="$PWD/target/packages/homebrew-tap/Casks/peroun.rb"
export HOMEBREW_NO_INSTALL_FROM_API=1
brew tap --force homebrew/cask
cd "$(brew --repository homebrew/cask)"
gh repo fork --remote --remote-name fork
git switch -c peroun
mkdir -p Casks/p
cp "$cask" Casks/p/peroun.rb
```

Delete the `caveats <<~EOS` … `EOS` block from `Casks/p/peroun.rb`, then:

```sh
brew audit --cask --new --online peroun
brew style --fix Casks/p/peroun.rb
git add Casks/p/peroun.rb
git commit -m "peroun $v (new cask)"
git push -u fork peroun
gh pr create --repo Homebrew/homebrew-cask --head MrArnon:peroun --title "peroun $v (new cask)" --web
```

The `--web` page shows the repository's checklist to fill in before the pull request is opened.

## Flathub

Not planned: Peroun runs the user's own programs (agent command-line tools, git, shells,
language servers), and a sandbox that allows that defeats itself and its review.

## Signing, later

The workflow signs macOS builds only when the repository has the `APPLE_CERTIFICATE`,
`APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGNING_IDENTITY` secrets (and notarizes them when
`APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` exist). Without them the app is ad-hoc signed,
which is what the README's first-launch steps describe.

Windows builds are signed only when the repository has `WINDOWS_CERTIFICATE` (a base64 PFX) and
`WINDOWS_CERTIFICATE_PASSWORD`, with `WINDOWS_TIMESTAMP_URL` for a timestamp server if wanted.
The workflow imports the certificate on the runner and gives the build its thumbprint. Without
them the build stays unsigned. This path is untested until a certificate exists.

Provenance attestations are not code signing: they need no secret and prove only which run of
the release workflow built a file.

## Owner checks

These are the owner's to confirm; nothing in the repository depends on them:

- that the code may be published under Apache-2.0;
- a trademark search for the name.
