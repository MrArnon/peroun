# Package manifests

Templates for the package managers that install Peroun. `cargo xtask packages <version>
<SHA256SUMS>` fills them from a release's checksums and writes the results under
`target/packages/`, laid out as each repository expects:

| Template | Becomes | Published in |
| --- | --- | --- |
| `homebrew/peroun.rb.tmpl` | `homebrew-tap/Casks/peroun.rb` | the `MrArnon/homebrew-tap` repository |
| `scoop/peroun.json.tmpl` | `scoop-bucket/bucket/peroun.json` | the `MrArnon/scoop-bucket` repository |
| `winget/*.yaml.tmpl` | `winget/manifests/p/Peroun/Peroun/<version>/` | a pull request to `microsoft/winget-pkgs`, by the owner |
| `apt/peroun.sources` (used as is) | `/etc/apt/sources.list.d/peroun.sources` on the user's machine | the `apt` release of `MrArnon/peroun`, whose indexes `cargo xtask apt-repo` writes |

Placeholders: `{{version}}`, and `{{sha256_<asset>}}` and `{{url_<asset>}}` for the assets listed
in `ASSETS` in `xtask/src/packages.rs`. The command fails when an asset is missing from
`SHA256SUMS` or a placeholder is unknown.

The release steps are in [docs/publishing.md](../docs/publishing.md).
