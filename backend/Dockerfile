FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
COPY openapi.yaml ./
RUN cargo build --release && strip target/release/wigmore-api

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* && useradd -r -u 10001 wigmore
COPY --from=build /src/target/release/wigmore-api /usr/local/bin/wigmore-api
USER wigmore
EXPOSE 8080
CMD ["wigmore-api", "serve"]
