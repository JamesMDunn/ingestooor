create table ingestooor.time_clob_fill(
  time timestamp without time zone not null,
  program_id smallint,
  market_id text,
  base_mint_id text,
  quote_mint_id text,
  taker_pubkey text,
  maker_pubkey text,
  quote_qty decimal,
  base_qty decimal,
  taker_fee decimal,
  maker_fee decimal,
  referrer text,
  referral_fee decimal
)

create type ingestooor.type_time_clob_fill as (
  time timestamp without time zone,
  program_id smallint,
  market_pubkey text,
  base_mint_pubkey text,
  quote_mint_pubkey text,
  taker_pubkey text,
  maker_pubkey text,
  quote_qty decimal,
  base_qty decimal,
  taker_fee decimal,
  maker_fee decimal,
  referrer text,
  referral_fee decimal
);

CREATE OR REPLACE procedure ingestooor.fn_insert_time_clob_fill (fill_data ingestooor.type_time_clob_fill []) AS $$ 
  BEGIN

  insert into indexer.lookup_mint(mint)
  select fd.base_mint_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_mint a
      where a.mint = smd.base_mint_pubkey
    )x
  union all
  select fd.quote_mint_pubkey
  from unnest(fill_data) as fd
  where not exists(
      select *
      from indexer.lookup_mint a
      where a.mint = smd.quote_mint_pubkey
    );

  insert into ingestooor.lookup_market(market_pubkey, program_id, base_mint_id, quote_mint_id)
  select smd.market_pubkey, smd.program_id, lbm.mint_id, lqm.mint_id
  from unnest(fill_data) as fd
    inner join indexer.lookup_mint lbm
      on fd.base_mint_pubkey
    inner join indexer.lookup_mint lqm
      on fd.quote_mint_pubkey
  where not exists(
      select *
      from ingestooor.lookup_market lm
      where lm.market_pubkey = fd.market_pubkey
    );

 insert into ingestooor.time_clob_fill(program_id, market_id, base_mint_id, quote_mint_id, taker_pubkey, maker_pubkey, quote_qty, base_qty, taker_fee, maker_fee, referrer, referral_fee)
 select fd.program_id,
    lm.market_id,
    lbm.mint_id, 
    lqm.mint_id,
    taker_pubkey,
    maker_pubkey,
    quote_qty,
    base_qty,
    taker_fee,
    maker_fee,
    referrer,
    referral_fee
  from unnest(fill_data) as fd
    inner join ingestooor.lookup_market lm
      on fd.market = lm.market;
    inner join indexer.lookup_mint lbm
      on fd.base_mint_pubkey
    inner join indexer.lookup_mint lqm
      on fd.quote_mint_pubkey
  END;
$$ LANGUAGE plpgsql;