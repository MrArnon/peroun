# Compiles and lints the workspace for Windows (`cargo xtask windows-check`).
FROM rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d

RUN apt-get update \
    && apt-get install -y --no-install-recommends mingw-w64 \
    && rm -rf /var/lib/apt/lists/*

ARG RUST_TOOLCHAIN
RUN test -n "$RUST_TOOLCHAIN" \
    && rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal \
       --component rustfmt,clippy,llvm-tools-preview --target x86_64-pc-windows-gnu \
    && rustup default "$RUST_TOOLCHAIN"
