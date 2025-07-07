# Ingestooor Concepts Overview

## Parsers

Parsers implement a filter and an invoke which can read txs and produce various dooots.  A single tx is sent through all parsers which match its filter.

## Dooots

### What the hell is a "Dooot"? 

I'm glad you asked!

Dooots represent structured data that is desired from a transaction. A parser can generate many dooots for a single tx.

Dooots were previously named "Schemas". The name was horrible and retired as the product matured. If you see a reference to "Schemas" please destroy it.

Dooots are loosely defines as being one of three logical types for discussion 
purposes: Global State, User State, and Event. State dooots define the state of something at a point in time whereby event dooots define an event that ocurred.  For example, "Token Transfer"
is an event and "Token Balance" is state. Similarly, a user state dooot is related to a particular wallet, and a global state dooot is not.

**Dooots could, should, and hopefully will be referred to as g-dooots, u-dooots, and e-dooots depending on their corresponding type.**

There is no code organization or naming convention to identify the dooot type. Left as an exercise for the future, or obvious interpretation by the developer.

### G-Dooots

These are dooots that define things that are global in nature, that is, not user specific.  The data they generate can be used by the dashboard to calculate values of positions, such as the MintUnderlyings which defines the amount of
token underlying a unit of a certain mint (like an LP or Kamino position).  This data is definitely used by analytics to show values of LP over time, or lending rates over time (sometimes not even over time and is just static data, like mint metadata).  **A global state dooot would not have a wallet pubkey as a field.**

All state emitted is assumed to be the state at the END of the transaction.  No intermediary states are emitted.

### U-Dooots

These are dooots that define a point in time state of a particular wallet - such as Token Balance or some position in a protocol.  They would have a wallet pubkey as one of the fields, and may or may not rely on other global state 
data to determine a position value.  These would almost exclusively be used by the Dashboard api (fetchers) to determine the value of a users position.

All state emitted is assumed to be the state at the END of the transaction.  No intermediary states are emitted.

### E-Dooots

As the title suggests, these are events - not state.  Token Transfer, Clob Fill, etc.  They would most often be used by analytics to get volume or top trades or whale watching. They may or may not be user specific.

### Creating a New Dooot

When you create a new dooot, you need to integrate it into the ingestion pipeline. This requires two steps:

1. **Add a task for the new dooot type** in `crates/engine/src/ingestooor.rs` around line 538-550:
   ```rust
   let your_new_dooot_task = ch_data_writer.make_inserter_task::<YourNewDoootType>()?;
   ```

2. **Add a variant in the select statement** in the same file around line 580-680:
   ```rust
   tokio::select! {
       // ... existing variants ...
       _ = your_new_dooot_task => {
           log::info!("Your new dooot task finished");
       }
   }
   ```

This ensures that your new dooot type is properly handled by the data writer and integrated into the async task management system. Without these additions, your dooot won't be processed by the ingestion pipeline.

### Adding Dooots to the ClickHouse Writer

New dooots must also be registered in the ClickHouse writer macro in `crates/state_initializer/src/ch_writer_lite.rs` around line 66:

```rust
define_ch_writer_lite! {
    // ... existing dooots ...
    (YourDoootName, YourDoootType, i_your_dooot_name),
}
```

The macro takes three parameters:
- `YourDoootName`: A descriptive name for the dooot
- `YourDoootType`: The actual Rust type of your dooot
- `i_your_dooot_name`: The ClickHouse table identifier (lowercase with underscores)

This registration is required for the state initializer to properly write your dooot data to ClickHouse during backfilling operations.

# Status and Progress

There is a Google sheet kept for tracking parsers and dooots of different types.

## [Google Sheet for Tracking Parsers and Dooots](https://docs.google.com/spreadsheets/d/1iKqy8YWqYgr7-wXYSgbk_0uADQbwJs49s1TrvBLOtPs/edit?usp=sharing)

The sheet also contains some notes on database dooots that need to change

# Pricing Engine

It has been discussed that a Pricing Engine component/service is going to need to be developed.  This component should read dooots from rabbit and adjust in-memory prices in realtime, and spit back out price messages (possibly also dooots).  The details of this component are not covered here - but I beleive that this needs created sooner than later to cover realtime pricing.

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

All parsers live here, and implement an `invoke` function that accept any `&impl TransactionLike`, mutate a `Vec<Dooot>` by pushing `Dooot` objects, and return an `anyhow::Result<()>`. If an error is returned, the entire transaction message NACK'd and put into the dead letter queue in RabbitMQ, to attempt reprocessing later. All other parser results are ignored at this point. This is to keep atomicity and ensure no data is lost in the long run.

# `libs` Directory Overview

## `step-common-rust`

This is a shared libraries where utility functions, trait and struct definitions, and other shared code lives. Very "hot" functions should be defined here and reviewed with scrutiny to ensure performance.
