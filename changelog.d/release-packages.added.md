- Each GitHub release carries installers for macOS (Apple silicon and Intel `.dmg`), Windows
  (`.msi`, setup `.exe` and a portable `.zip`) and Linux (`.deb`, `.rpm` and AppImage), with a
  `SHA256SUMS` file. On macOS install with `brew install --cask mrarnon/tap/peroun`; on Windows
  with `scoop bucket add peroun https://github.com/MrArnon/scoop-bucket` and
  `scoop install peroun`. The builds are not signed yet; the README gives the first-launch steps.
- The app ships its agent bridge, so chat sessions need only Node.js 22 or later and an installed,
  signed-in Claude Code.
- When Node.js or Claude Code is not on the `PATH`, Peroun also looks in the folders that common
  Node.js version managers use.
- THIRD_PARTY_NOTICES.md lists every shipped dependency with its license and copyright lines, and
  ships inside the app.
