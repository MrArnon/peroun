# Compiles and lints the workspace for Windows (`cargo xtask windows-check`).
FROM rust:1-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends mingw-w64 \
    && rm -rf /var/lib/apt/lists/*

RUN rustup toolchain install stable --profile minimal \
       --component rustfmt,clippy,llvm-tools-preview --target x86_64-pc-windows-gnu \
    && rustup default stable
