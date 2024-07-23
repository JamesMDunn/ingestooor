# Ingestooor Concepts Overview

## Parsers

Parsers implement a filter and an invoke which can read txs and produce various schemas.  A single tx is sent through all parsers which match its filter.

## Schemas

Schemas represent structured data that is desired from a transaction. A parser can generate many schemas for a single tx. Schemas are loosely defines as being one of three logical types for discussion 
purposes: Global State, User State, and Event. State schemas define the state of something at a point in time whereby event schemas define an event that ocurred.  For example, "Token Transfer"
is an event and "Token Balance" is state.

There is no code organization or naming convention to identify the schema type. Left as an exercise for the future, or obvious interpretation by the developer.

### Global State Schemas

These are schemas that define things that are global in nature, that is, not user specific.  The data they generate can be used by the dashboard to calculate values of positions, such as the MintUnderlyings which defines the amount of
token underlying a unit of a certain mint (like an LP or Kamino position).  This data is definitely used by analytics to show values of LP over time, or lending rates over time (sometimes not even over time and is just static data, like mint metadata).  **A global state schema would not have a wallet pubkey as a field.**

All state emitted is assumed to be the state at the END of the transaction.  No intermediary states are emitted.

### User State Schema

These are schemas that define a point in time state of a particular wallet - such as Token Balance or some position in a protocol.  They would have a wallet pubkey as one of the fields, and may or may not rely on other global state 
data to determine a position value.  These would almost exclusively be used by the Dashboard api (fetchers) to determine the value of a users position.

All state emitted is assumed to be the state at the END of the transaction.  No intermediary states are emitted.

### Event Schema

As the title suggests, these are events - not state.  Token Transfer, Clob Fill, etc.  They would most often be used by analytics to get volume or top trades or whale watching.

# Status and Progress

There is a Google sheet kept for tracking parsers and schemas of different types.

## [Google Sheet for Tracking Parsers and Schemas](https://docs.google.com/spreadsheets/d/1iKqy8YWqYgr7-wXYSgbk_0uADQbwJs49s1TrvBLOtPs/edit?usp=sharing)

The sheet also contains some notes on database schemas that need to change

# Pricing Engine

It has been discussed that a Pricing Engine component/service is going to need to be developed.  This component should read schemas from rabbit and adjust in-memory prices in realtime, and spit back out price messages (possibly also schemas).  The details of this component are not covered here - but I beleive that this needs created sooner than later to cover realtime pricing.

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
