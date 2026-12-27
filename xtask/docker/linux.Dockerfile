# Runs the full quality gate on Linux (`cargo xtask linux`).
# Debian's own nodejs is too old for Vite 8, so Node comes from the official image.
FROM node:24-bookworm-slim@sha256:57701ab7c5e907b8a28c043c4ae5dad66156fc2016bc05602f07d688cf2c0202 AS node

FROM rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d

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

RUN case "$(dpkg --print-architecture)" in \
       amd64) target=x86_64 sum=de50c507b1af1c336d4d2f509af572a432a635d5555168d9990648a537ad4e1a ;; \
       arm64) target=aarch64 sum=73c7779ddadec62e9186622613e2ac6c3afa5501b7dfbbefe06c095e053a54b9 ;; \
       *) echo "no cargo-binstall build for $(dpkg --print-architecture)" >&2; exit 1 ;; \
    esac \
    && curl -fsSL --proto '=https' --tlsv1.2 -o /tmp/cargo-binstall.tgz \
       "https://github.com/cargo-bins/cargo-binstall/releases/download/v1.31.0/cargo-binstall-${target}-unknown-linux-musl.tgz" \
    && echo "${sum}  /tmp/cargo-binstall.tgz" | sha256sum -c - \
    && tar -xzf /tmp/cargo-binstall.tgz -C /usr/local/cargo/bin cargo-binstall \
    && rm /tmp/cargo-binstall.tgz \
    && cargo binstall -y --locked \
       cargo-nextest@0.9.154 cargo-llvm-cov@0.9.4 cargo-deny@0.22.3 cargo-machete@0.10.1 \
       taplo-cli@0.10.0 typos-cli@1.53.0

RUN arch="$(dpkg --print-architecture)" \
    && case "$arch" in \
       amd64) sum=8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8 ;; \
       arm64) sum=325e971b6ba9bfa504672e29be93c24981eeb1c07576d730e9f7c8805afff0c6 ;; \
       *) echo "no actionlint build for $arch" >&2; exit 1 ;; \
    esac \
    && curl -fsSL --proto '=https' --tlsv1.2 -o /tmp/actionlint.tar.gz \
       "https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_${arch}.tar.gz" \
    && echo "${sum}  /tmp/actionlint.tar.gz" | sha256sum -c - \
    && tar -xzf /tmp/actionlint.tar.gz -C /usr/local/bin actionlint \
    && rm /tmp/actionlint.tar.gz
