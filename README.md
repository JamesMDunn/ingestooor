# Environment Setup

1. Install [Rust](https://www.rust-lang.org/learn/get-started)
2. Install [rust-analyzer](https://rust-analyzer.github.io/)
3. Copy `.env.example` to `.env` and add your RabbitMQ connection string, RPC token, **AND YOUR DEBUG USERNAME**

# Quickstart

```bash
git clone git@github.com:step-finance/step-ingestooor.git

cd step-ingestooor

./run.sh
```

# Linting, Testing, and Formatting

There are many utility commands in cargo to help with linting, testing, and formatting. Here are a few:

```bash
cargo clippy # Linting, will ruin your day

cargo fix # Auto-fixes linting errors, if possible

cargo fix --allow-dirty --allow-staged # Auto-fixes linting errors, even if the working directory is dirty or there are staged changes

cargo fmt # Reads rules from rustfmt.toml and formats the code

cargo test # Runs all tests

cargo test -- --nocapture # Runs all tests and shows stdout/stderr
```

Add `--help` to any of these commands to see more options.

# `crates` Directory Overview

## `engine`

This is the actual binary of `ingestooor` that runs RabbitMQ setup, cache connection, RPC conneciton, etc. and finally the actual ingestion.

## `idl-gens`

Using our fork of [anchor-gen](https://github.com/step-finance/anchor-gen), we generate Rust types from the IDLs and store them here, and export each one in it's own `pub mod` module. See [`lib.rs`](https://github.com/step-finance/step-ingestooor/blob/main/crates/idl-gens/src/lib.rs) and its usage in [`jupiter.rs`](https://github.com/step-finance/step-ingestooor/blob/main/crates/parsers/src/swaps/jupiter.rs#L5)

## `parsers`

All parsers live here, and implement an `invoke` function that accept any `&impl TransactionLike`, mutate a `Vec<Schema>` by pusing PostgreSQL-compatible `Schema` objects, and return an `anyhow::Result<()>`. If an error is returned, the entire transaction message NACK'd and put into the dead letter queue in RabbitMQ, to attempt reprocessing later. All other parser results are ignored at this point. This is to keep atomicity and ensure no data is lost in the long run.

## `sdk`

This is a shared library where utility functions, trait and struct definitions, and other shared code lives. Very "hot" functions should be defined here and reviewed with scrutiny to ensure performance.
