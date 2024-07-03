FROM rust:1.76-slim-bullseye as build

# Create a new empty shell project
WORKDIR /app/crates
RUN cargo new --bin temp

# Copy over the manifests
WORKDIR /app
COPY ./Cargo.lock ./Cargo.lock
COPY ./Cargo.toml ./Cargo.toml

RUN apt-get update && apt-get install -y pkg-config libssl-dev

# Build the dependencies
# TODO this actually doesn't work because the dummy project
#      doesn't imclude the crates. Need to find a better way.
RUN cargo build --release

# Remove the dummy project
RUN rm -r /app/crates
RUN rm -r /app/target/release/temp

# Copy the source tree
COPY ./crates /app/crates

# Build for release
RUN cargo build --release --bin step-ingestooor-engine

FROM debian:bullseye-slim as runtime
RUN apt update && apt-get install -y ca-certificates
COPY --from=build /app/target/release/step-ingestooor-engine .
CMD ["./step-ingestooor-engine"]
