CREATE TABLE indexer.lookup_account (
  account_id SERIAL PRIMARY KEY,
  account_pubkey TEXT not null,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on indexer.lookup_account (account_pubkey);
