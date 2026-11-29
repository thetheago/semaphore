# Toolchain for building the Linux packages (.deb / .AppImage) without
# installing Rust or the Tauri system libraries on the host.
# Used by `make` — see the Makefile at the repository root.
FROM node:22-bookworm AS node

FROM rust:1.88-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        libwebkit2gtk-4.1-dev \
        libayatana-appindicator3-dev \
        librsvg2-dev \
        libssl-dev \
        libxdo-dev \
        patchelf \
        file \
        xdg-utils \
    && rm -rf /var/lib/apt/lists/*

COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s /usr/local/lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
    && ln -s /usr/local/lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx

# The build runs as the host user (so files in target/ and node_modules/ stay
# owned by you); cargo and npm caches are mounted from the host.
ENV CARGO_HOME=/cache/cargo \
    npm_config_cache=/cache/npm \
    HOME=/tmp \
    PATH=/usr/local/cargo/bin:$PATH \
    APPIMAGE_EXTRACT_AND_RUN=1

WORKDIR /src
