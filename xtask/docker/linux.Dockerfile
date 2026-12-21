# Runs the full quality gate on Linux (`cargo xtask linux`).
# Debian's own nodejs is too old for Vite 8, so Node comes from the official image.
FROM node:24-bookworm-slim AS node

FROM rust:1-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev libayatana-appindicator3-dev \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

ARG RUST_TOOLCHAIN
RUN test -n "$RUST_TOOLCHAIN" \
    && rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal \
       --component rustfmt,clippy,llvm-tools-preview \
    && rustup default "$RUST_TOOLCHAIN"

# The gate runs as the host user, so the caches it writes must not belong to root.
RUN mkdir -p /cache/cargo /cache/npm && chmod 1777 /cache /cache/cargo /cache/npm

RUN curl -L --proto '=https' --tlsv1.2 -sSf \
       https://raw.githubusercontent.com/cargo-bins/cargo-binstall/v1.31.0/install-from-binstall-release.sh \
       | bash \
    && cargo binstall -y --locked \
       cargo-nextest@0.9.154 cargo-llvm-cov@0.9.4 cargo-deny@0.22.3 cargo-machete@0.10.1 \
       taplo-cli@0.10.0 typos-cli@1.53.0

ARG ACTIONLINT_VERSION=1.7.12
RUN arch="$(dpkg --print-architecture)" \
    && curl -fsSL "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_${arch}.tar.gz" \
       | tar -xz -C /usr/local/bin actionlint
