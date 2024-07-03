# Step Ingestooor State Initializer

## Setup and running the state initializer

1. Clone the repository

   ```sh
   git clone git@github.com:step-finance/step-ingestooor.git
   ```

2. Implement `StateSource` for the parser you wish to backfill for.

3. See which options you need for your backfill

   ```sh
   cargo run --bin state_initializer -- -h
   ```

   Note how you must pass an aditional `--` before the binary's flags. Otherwise any flags passed without this, are passed to `cargo`.

4. Ensure your environment variables are set for the correct environment you wish to backfill to
5. Run your backfill

   Example:

   ```sh
   cargo run --bin state_initializer -- -p TeamRacoonsReferrals --batch-size 1000 --data "Any extra data you'd like to pass in"
   ```
