create table indexer.time_sol_transfer (
  time timestamp without time zone not null,
  source_account_id integer not null,
  destination_account_id integer not null,
  amount bigint not null,
  parent_program_id integer
);

select create_hypertable('indexer.time_sol_transfer', 'time', chunk_time_interval => INTERVAL '1 day');
create index on indexer.time_sol_transfer(source_account_id, time);
create index on indexer.time_sol_transfer(destination_account_id, time);

select add_reorder_policy('indexer.time_sol_transfer', 'time_sol_transfer_source_account_id_time_idx');

create type indexer.type_time_sol_transfer as (
  time timestamp without time zone,
  source_pubkey text,
  destination_pubkey text,
  amount bigint,
  parent_program text
);

create or replace procedure indexer.fn_insert_time_sol_transfer (transfer_data indexer.type_time_sol_transfer []) as $$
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
    );

  insert into indexer.time_sol_transfer(
    time,
    source_account_id,
    destination_account_id,
    amount,
    parent_program_id
  )
  select
    td.time,
    a1.account_id,
    a2.account_id,
    td.amount,
    p.program_id
  from unnest(transfer_data) as td
  join indexer.lookup_account a1 on a1.account_pubkey = td.source_pubkey
  join indexer.lookup_account a2 on a2.account_pubkey = td.destination_pubkey
  left join indexer.lookup_program p on p.program_pubkey = td.parent_program
  on conflict do nothing;

  END;
$$ language plpgsql;