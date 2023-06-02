--serum market info table
CREATE TABLE indexer.lookup_serum_markets (
  market_id SERIAL PRIMARY KEY,
  market TEXT not null,
  program TEXT,
  base_mint TEXT,
  quote_mint TEXT,
  market_account_data BYTEA,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on indexer.lookup_serum_markets (market);
create index on indexer.lookup_serum_markets (base_mint);
create index on indexer.lookup_serum_markets (quote_mint);

create table ingestooor.time_clob_fill(
    time timestamp without time zone not null,
    protocol smallint,
    protocol_version smallint,
    market text,
    taker text,
    maker text,
    quote_qty decimal,
    base_qty decimal,
    taker_fee decimal,
    maker_fee decimal,
    referrer text,
    referral_fee decimal
)

-- function to take arrays of type_serum_market_data and insert values, creating lookup_serum_markets when needed
create type indexer.type_serum_market_data as (
  market text,
  ten_pct_ask numeric,
  ten_pct_bid numeric,
  total_ask numeric,
  total_bid numeric,
  ten_pct_ask_usd numeric,
  ten_pct_bid_usd numeric,
  total_ask_usd numeric,
  total_bid_usd numeric,
  volume_24h numeric
);
CREATE OR REPLACE procedure indexer.fn_insert_time_serum_market_data (serum_market_data indexer.type_serum_market_data []) AS $$ 
  BEGIN
  insert into indexer.lookup_serum_markets(market)
  select smd.market
  from unnest(serum_market_data) as smd(market)
  where not exists(
      select *
      from indexer.lookup_serum_markets a
      where a.market = smd.market
    );
  insert into indexer.time_serum_market_data(market_id, ten_pct_ask, ten_pct_bid, total_ask, total_bid, ten_pct_ask_usd, ten_pct_bid_usd, total_ask_usd, total_bid_usd, volume_24h)
  select lsm.market_id,
    smd.ten_pct_ask,
    smd.ten_pct_bid,
    smd.total_ask,
    smd.total_bid,
    smd.ten_pct_ask_usd,
    smd.ten_pct_bid_usd,
    smd.total_ask_usd,
    smd.total_bid_usd,
    smd.volume_24h
  from unnest(serum_market_data) as smd(market, ten_pct_ask, ten_pct_bid, total_ask, total_bid, ten_pct_ask_usd, ten_pct_bid_usd, total_ask_usd, total_bid_usd, volume_24h)
    join indexer.lookup_serum_markets lsm on smd.market = lsm.market;
  END;
$$ LANGUAGE plpgsql;