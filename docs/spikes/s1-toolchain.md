# Spike S1: toolchain

- Date: 2026-12-21
- Machine: macOS 26.7 on Apple silicon (arm64), Docker through colima
- Question: can this machine build a Tauri 2 + React app for macOS, Linux and Windows?
- Answer: **yes**.

## Versions

| Tool | Version |
| --- | --- |
| rustc | 1.100.1 (stable, via Homebrew `rustup`) |
| tauri-cli | 2.13.1 |
| Node.js | 26.7.0 |
| create-tauri-app | 4.8.0 (`react-ts` template; React 19, Vite 8, TypeScript 6) |
| Docker | 29.7.2 |

Quality tools installed: cargo-deny, cargo-nextest, cargo-llvm-cov, cargo-machete, taplo, typos,
actionlint.

## Results

| Step | Result | Time |
| --- | --- | --- |
| Scaffold Tauri 2 react-ts app | pass | 1 s |
| `npm install` | pass | 30 s |
| macOS debug build (`tauri build --debug --no-bundle`) | pass | 41 s |
| macOS app starts and stays up for 8 s | pass | 8 s |
| Linux build image (`rust:1-bookworm` + WebKitGTK 4.1, GTK 3, librsvg, OpenSSL) | pass | 258 s |
| Linux `cargo build` in that image (arm64) | pass | 62 s |
| Windows check image (`rust:1-bookworm` + mingw-w64) | pass | 99 s |
| `cargo check --target x86_64-pc-windows-gnu` | pass | 42 s |

## Notes

- Rust from Homebrew `rustup` is not on `PATH` by default. Add
  `export PATH="$HOME/.cargo/bin:$(brew --prefix rustup)/bin:$PATH"` to the shell profile.
- Linux is built on arm64 here; x64 Linux and real Windows runs are left to the CI matrix.
- The Windows step is a compile check only (GNU target). Running the app on Windows needs a
  Windows machine or CI runner (MSVC target).
- The container recipes become `cargo xtask linux` and `cargo xtask windows-check`.
