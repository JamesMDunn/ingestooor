FROM rust:1.77-slim-bullseye as build

RUN apt-get update && apt-get install -y pkg-config libssl-dev git openssh-client libclang-dev

RUN mkdir -p -m 0600 ~/.ssh && ssh-keyscan github.com >> ~/.ssh/known_hosts

# can't easily do a cargo check with a dummy project to cache dependencies
# because of cargo workspace

# Copy the source tree
WORKDIR /app
COPY ./.cargo/config.toml ./.cargo/config.toml
COPY ./Cargo.lock ./Cargo.lock
COPY ./Cargo.toml ./Cargo.toml
COPY ./crates ./crates

RUN ls -la /app/crates

# Build for release
RUN --mount=type=ssh cargo build --release --bin step-ingestooor-engine

FROM debian:bullseye-slim as runtime
RUN apt update && apt-get install -y ca-certificates
COPY --from=build /app/target/release/step-ingestooor-engine .
CMD ["./step-ingestooor-engine"]
