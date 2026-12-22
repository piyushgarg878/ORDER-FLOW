# Build on a machine with RAM to spare (CI or a laptop), not on the 2 GB host.
FROM rust:1-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
# Cache dependencies: build a stub first.
RUN mkdir src && echo "fn main(){}" > src/main.rs && echo "" > src/lib.rs \
    && cargo build --release && rm -rf src
COPY src ./src
COPY migrations ./migrations
RUN touch src/main.rs src/lib.rs && cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* && useradd -r -u 10001 orderflow
COPY --from=build /src/target/release/orderflow-backend /usr/local/bin/orderflow-backend
USER orderflow
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl -fsS http://127.0.0.1:8080/health || exit 1
CMD ["orderflow-backend"]
