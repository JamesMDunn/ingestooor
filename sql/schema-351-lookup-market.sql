--serum market info table
CREATE TABLE ingestooor.lookup_market (
  market_id SERIAL PRIMARY KEY,
  market_pubkey TEXT not null,
  program_id INTEGER not null,
  base_mint_id INTEGER not null,
  quote_mint_id INTEGER not null,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on ingestooor.lookup_market (market_pubkey);
create index on ingestooor.lookup_market (program_id);
create index on ingestooor.lookup_market (base_mint_id);
create index on ingestooor.lookup_market (quote_mint_id);
