# OpenBoard as a web app: the Svelte page (web/ui) and the Rust server that carries it (web/server).
# Build it from the repository root, since the server compiles the shared core and AGENTS.md in:
#   docker compose up -d --build

FROM --platform=$BUILDPLATFORM node:24-alpine AS ui
WORKDIR /src/web/ui
COPY web/ui/package.json web/ui/package-lock.json ./
RUN npm ci --no-fund --no-audit
COPY web/ui ./
RUN npm run build

FROM rust:1-alpine AS rust
# C tools for the bundled SQLite and D-Bus.
RUN apk add --no-cache build-base perl linux-headers
# On ARM, GCC calls atomics helpers from its own library, which Rust's static link leaves out.
ENV CFLAGS_aarch64_unknown_linux_musl=-mno-outline-atomics
WORKDIR /src
COPY AGENTS.md ./
COPY core core
COPY web/Cargo.toml web/Cargo.lock web/
COPY web/cli web/cli
COPY web/server web/server
WORKDIR /src/web
ARG TARGETARCH

# The caches keep a rebuild after a code change to the crates that changed.
FROM rust AS server
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/web/target,id=openboard-target-$TARGETARCH \
    cargo build --release --locked -p openboard-web && cp target/release/openboard /openboard

FROM rust AS build-cli
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/web/target,id=openboard-target-$TARGETARCH \
    cargo build --release --locked -p openboard-cli && cp target/release/openboard-cli /openboard-cli

# Only the client, for a Linux machine without Rust:
#   docker build --target cli --output . .
FROM scratch AS cli
COPY --from=build-cli /openboard-cli /

FROM alpine:3
# git reads linked commits; tzdata makes TZ work, for the backups' names.
RUN apk add --no-cache git tzdata \
    # Mounted repositories belong to another user than this one.
    && git config --system --add safe.directory '*' \
    && adduser -D -u 1000 openboard \
    && install -d -o openboard -g openboard /data
COPY --from=server /openboard /usr/local/bin/openboard
COPY --from=ui /src/web/ui/dist /usr/share/openboard
ENV OPENBOARD_STORE=/data/OpenBoard.sqlite \
    OPENBOARD_UI=/usr/share/openboard \
    OPENBOARD_LISTEN=0.0.0.0:8080
USER openboard
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD wget -qO /dev/null http://127.0.0.1:8080/api/health
CMD ["openboard"]
