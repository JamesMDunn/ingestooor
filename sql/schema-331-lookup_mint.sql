--mint info table
CREATE TABLE indexer.lookup_mint (
  mint_id SERIAL PRIMARY KEY,
  mint TEXT not null,
  spl_version smallint not null default 1,
  decimals smallint,
  symbol TEXT,
  name TEXT,
  logouri TEXT,
  tags TEXT,
  coin_gecko TEXT,
  website TEXT,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc'),
  price_backfilled boolean default false,
  valid_mint boolean default null
);
create unique index on indexer.lookup_mint (mint);
create index on indexer.lookup_mint (symbol);