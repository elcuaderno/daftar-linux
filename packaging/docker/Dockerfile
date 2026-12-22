# syntax=docker/dockerfile:1
# daftar-cli in a container, to serve a vault to agents over HTTP
# (`daftar-cli mcp --http`, docs/specs/mcp-http.md). Built from the
# repository's root: `docker build -f packaging/docker/Dockerfile .`
# Dependabot moves the digests.
FROM rust:1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p daftar-cli \
    && cp target/release/daftar-cli /usr/local/bin/daftar-cli

FROM debian:trixie-slim@sha256:faa19aad47c2bab02ff384beff2e98af8a452d6a089015a639b502e123d48979
# git and ssh pull the clone with its deploy key; tini, as PID 1, passes
# Docker's SIGTERM on and reaps the processes git leaves.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git openssh-client tini \
    && rm -rf /var/lib/apt/lists/* \
    # A mounted clone is often owned by another user, which git refuses.
    && git config --system --add safe.directory '*' \
    # A real entry with a home: ssh refuses a uid that /etc/passwd does not name.
    && useradd --uid 10001 --user-group --create-home --shell /usr/sbin/nologin daftar
# GitHub's host keys, as `gh api meta` gives them, so the first pull needs no prompt.
COPY packaging/docker/github_known_hosts /etc/ssh/ssh_known_hosts
COPY --from=build /usr/local/bin/daftar-cli /usr/local/bin/daftar-cli
ENV DAFTAR_VAULT=/vault
# By number, so `runAsNonRoot` can tell it is not root. A clone or a key of
# another owner: docs/specs/mcp-http.md, section 4.
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["tini", "--", "daftar-cli"]
# Read-only, and refused to start without a token in $DAFTAR_MCP_TOKEN.
CMD ["mcp", "--http", "0.0.0.0:8080", "--read-only"]
