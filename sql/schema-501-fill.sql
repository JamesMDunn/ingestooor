create table indexer.time_clob_fill(
  time timestamp without time zone not null,
  program_id smallint not null,
  market_id integer not null,
  base_mint_id integer not null,
  quote_mint_id integer not null,
  taker_account_id integer not null,
  maker_account_id integer not null,
  buy_side boolean not null,
  base_qty double precision not null,
  price double precision not null,
  taker_fee double precision not null,
  maker_fee double precision not null,
  referrer_account_id text,
  referral_fee double precision not null,
  inserted_at timestamp without time zone not null default now()
);
select create_hypertable('indexer.time_clob_fill', 'time', chunk_time_interval => INTERVAL '7 days');
create index on indexer.time_clob_fill(market_id, time);
create index on indexer.time_clob_fill(taker_account_id, time);
create index on indexer.time_clob_fill(maker_account_id, time);
SELECT add_reorder_policy('indexer.time_clob_fill', 'time_clob_fill_market_id_time_idx');
ALTER TABLE indexer.time_clob_fill SET (
  timescaledb.compress,
  timescaledb.compress_segmentby = 'market_id'
);
SELECT add_compression_policy('indexer.time_clob_fill', compress_after=>'8 days'::interval);

create type indexer.type_time_clob_fill as (
  time timestamp without time zone,
  program_id smallint,
  market_pubkey text,
  base_mint_pubkey text,
  quote_mint_pubkey text,
  taker_pubkey text,
  maker_pubkey text,
  buy_side boolean,
  base_qty double precision,
  price double precision,
  taker_fee double precision,
  maker_fee double precision,
  referrer_pubkey text,
  referral_fee double precision
);

CREATE OR REPLACE procedure indexer.fn_insert_time_clob_fill (fill_data indexer.type_time_clob_fill []) AS $$ 
  BEGIN

  insert into indexer.lookup_mint(mint)
  select fd.base_mint_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_mint a
      where a.mint = fd.base_mint_pubkey
    )
  union
  select fd.quote_mint_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_mint a
      where a.mint = fd.quote_mint_pubkey
    )
  on conflict do nothing;

  insert into indexer.lookup_account(account_pubkey)
  select fd.taker_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_account a
      where a.account_pubkey = fd.taker_pubkey
    )
  union
  select fd.maker_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_account a
      where a.account_pubkey = fd.maker_pubkey
    )
  union
  select fd.referrer_pubkey
  from unnest(fill_data) as fd
  where fd.referrer_pubkey is not null 
    and not exists(
      select *
      from indexer.lookup_account a
      where a.account_pubkey = fd.referrer_pubkey
    )
  on conflict do nothing;

  insert into indexer.lookup_market(market_pubkey, program_id, base_mint_id, quote_mint_id)
  select fd.market_pubkey, fd.program_id, lbm.mint_id, lqm.mint_id
  from unnest(fill_data) as fd
    inner join indexer.lookup_mint lbm
      on fd.base_mint_pubkey = lbm.mint
    inner join indexer.lookup_mint lqm
      on fd.quote_mint_pubkey = lqm.mint
  where not exists(
      select *
      from indexer.lookup_market lm
      where lm.market_pubkey = fd.market_pubkey
    )
  on conflict do nothing;

 insert into indexer.time_clob_fill(time, program_id, market_id, base_mint_id, quote_mint_id, taker_account_id, maker_account_id, buy_side, base_qty, price, taker_fee, maker_fee, referrer_account_id, referral_fee)
 select fd.time,
    fd.program_id,
    lm.market_id,
    lbm.mint_id,
    lqm.mint_id,
    ta.account_id,
    ma.account_id,
    fd.buy_side,
    fd.base_qty,
    fd.price,
    fd.taker_fee,
    fd.maker_fee,
    ra.account_id,
    fd.referral_fee
  from unnest(fill_data) as fd
    inner join indexer.lookup_market lm
      on fd.market_pubkey = lm.market_pubkey
    inner join indexer.lookup_mint lbm
      on fd.base_mint_pubkey = lbm.mint
    inner join indexer.lookup_mint lqm
      on fd.quote_mint_pubkey = lqm.mint
    inner join indexer.lookup_account ta
      on fd.taker_pubkey = ta.account_pubkey
    inner join indexer.lookup_account ma
      on fd.maker_pubkey = ma.account_pubkey
    left outer join indexer.lookup_account ra
      on fd.referrer_pubkey = ra.account_pubkey;
  END;
$$ LANGUAGE plpgsql;