create table indexer.time_token_transfer (
  time timestamp without time zone not null,
  source_account_id integer not null,
  destination_account_id integer not null,
  mint_id integer not null,
  amount bigint not null,
  parent_program_id integer
);

select create_hypertable('indexer.time_token_transfer', 'time', chunk_time_interval => INTERVAL '1 day');

-- select add_reorder_policy('indexer.time_token_transfer', 'time_token_transfer_source_account_id_time_idx');
select add_retention_policy('indexer.time_token_transfer', INTERVAL '4 days', true);

create type indexer.type_time_token_transfer as (
  time timestamp without time zone,
  source_pubkey text,
  destination_pubkey text,
  mint_pubkey text,
  amount bigint,
  parent_program text
);

create or replace procedure indexer.fn_insert_time_token_transfer (transfer_data indexer.type_time_token_transfer []) as $$
  BEGIN

  insert into indexer.lookup_account(account_pubkey)
  select td.source_pubkey
  from unnest(transfer_data) as td
  where not exists(
      select *
      from indexer.lookup_account a
      where a.account_pubkey = td.source_pubkey
    )
  union
  select td.destination_pubkey
  from unnest(transfer_data) as td
  where not exists(
      select *
      from indexer.lookup_account a
      where a.account_pubkey = td.destination_pubkey
    )
  on conflict do nothing;

  insert into indexer.lookup_mint(mint)
  select td.mint_pubkey
  from unnest(transfer_data) as td
  where not exists(
      select 1
      from indexer.lookup_mint m
      where m.mint = td.mint_pubkey
    )
  on conflict do nothing;

  insert into indexer.time_token_transfer(
    time,
    source_account_id,
    destination_account_id,
    mint_id,
    amount,
    parent_program_id
  )
  select
    td.time,
    a1.account_id,
    a2.account_id,
    m.mint_id,
    td.amount,
    p.program_id
  from unnest(transfer_data) as td
  join indexer.lookup_account a1 on a1.account_pubkey = td.source_pubkey
  join indexer.lookup_account a2 on a2.account_pubkey = td.destination_pubkey
  join indexer.lookup_mint m on m.mint = td.mint_pubkey
  left join indexer.lookup_program p on p.program_pubkey = td.parent_program
  on conflict do nothing;
 
  END;
$$ language plpgsql;