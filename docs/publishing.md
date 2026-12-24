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
   the crate and package manifests, and the version in the README's Linux commands.
2. Run `cargo xtask check` and `cargo xtask windows-check`, then commit
   `chore(<scope>): release <version>`.
3. Push `main`, then the tag: `git tag v<version> && git push origin v<version>`.
4. The [release workflow](../.github/workflows/release.yml) builds every bundle, checks that the
   tag matches the app version, and publishes the release "Peroun <version>" with the notes from
   CHANGELOG.md, every bundle and `SHA256SUMS`.

## Release files

| File | System |
| --- | --- |
| `Peroun_<v>_aarch64.dmg`, `Peroun_<v>_x64.dmg` | macOS, Apple silicon and Intel |
| `Peroun_<v>_x64_en-US.msi`, `Peroun_<v>_x64-setup.exe` | Windows installers |
| `Peroun_<v>_x64-portable.zip` | Windows, unpacked app for Scoop |
| `Peroun_<v>_amd64.deb`, `Peroun-<v>-1.x86_64.rpm`, `Peroun_<v>_amd64.AppImage` | Linux |
| `SHA256SUMS` | Checksums of all of the above |

## Homebrew tap and Scoop bucket

After the release workflow has finished, fill the manifests from the release checksums:

```sh
v=0.4.2
gh release download "v$v" --repo MrArnon/peroun --pattern SHA256SUMS --dir "/tmp/peroun-$v"
cargo xtask packages "$v" "/tmp/peroun-$v/SHA256SUMS"
```

This writes `target/packages/homebrew-tap/Casks/peroun.rb` and
`target/packages/scoop-bucket/bucket/peroun.json`. The first time, create the two public
repositories:

```sh
gh repo create MrArnon/homebrew-tap --public --description "Homebrew tap for Peroun"
gh repo create MrArnon/scoop-bucket --public --description "Scoop bucket for Peroun"
```

Then, for each release:

```sh
gh repo clone MrArnon/homebrew-tap /tmp/homebrew-tap
mkdir -p /tmp/homebrew-tap/Casks
cp target/packages/homebrew-tap/Casks/peroun.rb /tmp/homebrew-tap/Casks/
git -C /tmp/homebrew-tap add Casks/peroun.rb
git -C /tmp/homebrew-tap commit -m "peroun $v"
git -C /tmp/homebrew-tap push

gh repo clone MrArnon/scoop-bucket /tmp/scoop-bucket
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

## winget, later

`cargo xtask packages` also writes a winget manifest under
`target/packages/winget/manifests/p/Peroun/Peroun/<version>/`. To submit it from the owner's
account: fork `microsoft/winget-pkgs`, copy that folder to the same path in the fork, run
`winget validate --manifest <folder>` on Windows, and open a pull request. Microsoft reviews it
before `winget install Peroun.Peroun` works.

## Signing, later

The workflow signs macOS builds only when the repository has the `APPLE_CERTIFICATE`,
`APPLE_CERTIFICATE_PASSWORD` and `APPLE_SIGNING_IDENTITY` secrets (and notarizes them when
`APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` exist). Without them the app is ad-hoc signed,
which is what the README's first-launch steps describe. Windows builds are not signed.

## Owner checks

These are the owner's to confirm; nothing in the repository depends on them:

- that the code may be published under Apache-2.0;
- a trademark search for the name.
