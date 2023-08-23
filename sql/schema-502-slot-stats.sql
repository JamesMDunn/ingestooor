-- Active: 1692653430923@@tsdb-pre.step.finance@42069@tsdb
create type indexer.type_slot_stats_program_counts as (
  program_id integer,
  tx_success_count integer,
  tx_error_count integer
);

create type indexer.type_slot_stats_mint_counts as (
  mint_id integer,
  new_account_count integer
);

--slot stats
create table indexer.time_slot_stats(
  time timestamp without time zone not null,
  slot bigint not null,
  tx_success_count integer not null,
  tx_success_fees bigint not null,
  tx_success_fees_priority bigint not null,
  tx_error_count integer not null,
  tx_error_fees bigint not null,
  tx_error_fees_priority bigint not null,
  tx_vote_count integer not null,
  tx_vote_fees bigint not null,
  tx_vote_error_count integer not null,
  tx_vote_error_fees bigint not null,

  programs indexer.type_slot_stats_program_counts[] not null,
  payers integer[] not null,
  mints indexer.type_slot_stats_mint_counts[] not null,

  new_mints_fungible_count integer not null,
  new_mints_nonfungible_count integer not null,

  info text,
  inserted_at timestamp without time zone not null default now()
);
select create_hypertable('indexer.time_slot_stats', 'time', chunk_time_interval => INTERVAL '1 days');
select add_retention_policy('indexer.time_slot_stats', INTERVAL '4 days', true);

--we should have created defaults
alter table indexer.time_slot_stats alter column tx_success_count set default 0;
alter table indexer.time_slot_stats alter column tx_success_fees set default 0;
alter table indexer.time_slot_stats alter column tx_success_fees_priority set default 0;
alter table indexer.time_slot_stats alter column tx_error_count set default 0;
alter table indexer.time_slot_stats alter column tx_error_fees set default 0;
alter table indexer.time_slot_stats alter column tx_error_fees_priority set default 0;
alter table indexer.time_slot_stats alter column tx_vote_count set default 0;
alter table indexer.time_slot_stats alter column tx_vote_fees set default 0;
alter table indexer.time_slot_stats alter column tx_vote_error_count set default 0;
alter table indexer.time_slot_stats alter column tx_vote_error_fees set default 0;
alter table indexer.time_slot_stats alter column programs set default '{}';
alter table indexer.time_slot_stats alter column payers set default '{}';
alter table indexer.time_slot_stats alter column mints set default '{}';
alter table indexer.time_slot_stats alter column new_mints_fungible_count set default 0;
alter table indexer.time_slot_stats alter column new_mints_nonfungible_count set default 0;

--we also use this table for validator and skipped slot purposes
alter table indexer.time_slot_stats add column validator_id integer;
alter table indexer.time_slot_stats add column is_confirmed boolean not null default true;
--by having this constraint, we can use an upsert when adding validator detail
delete from indexer.time_slot_stats
where (time, slot) in (
	select time, slot
	from indexer.time_slot_stats ss
	group by time, slot
	having count(*) > 1
);
alter table indexer.time_slot_stats add constraint time_slot_slot_stats_uniq primary key (time, slot);
-- alter table indexer.time_slot_stats drop column validator_id;
-- alter table indexer.time_slot_stats drop column is_confirmed;
-- alter table indexer.time_slot_stats drop constraint time_slot_stats_pk;

--type and proc to insert
create type indexer.type_time_slot_stats as (
  time timestamp without time zone,
  slot bigint,
  tx_success_count integer,
  tx_success_fees bigint,
  tx_success_fees_priority bigint,
  tx_error_count integer,
  tx_error_fees bigint,
  tx_error_fees_priority bigint,
  tx_vote_count integer,
  tx_vote_fees bigint,
  tx_vote_error_count integer,
  tx_vote_error_fees bigint,

  programs text[],
  program_success_counts integer[],
  program_error_counts integer[],

  payers text[],

  mints text[],
  mint_new_account_counts integer[],

  new_mints_fungible_count integer,
  new_mints_nonfungible_count integer,

  info text
);

CREATE OR REPLACE procedure indexer.fn_insert_time_slot_stats (slot_data indexer.type_time_slot_stats[]) AS $$ 
  BEGIN

  insert into indexer.lookup_mint(mint)
  select m
  from unnest(slot_data) as sd
    cross join unnest(sd.mints) as m
  where not exists (select 1 from indexer.lookup_mint where mint = m)
  on conflict do nothing;

  insert into indexer.lookup_account(account_pubkey)
  select p
  from unnest(slot_data) as sd
    cross join unnest(sd.payers) as p
  where not exists (select 1 from indexer.lookup_account where account_pubkey = p)
  on conflict do nothing;

  insert into indexer.lookup_program(program_pubkey)
  select p
  from unnest(slot_data) as sd
    cross join unnest(sd.programs) as p
  where not exists (select 1 from indexer.lookup_program where program_pubkey = p)
  on conflict do nothing;

 insert into indexer.time_slot_stats(time, slot, tx_success_count, tx_success_fees, tx_success_fees_priority, tx_error_count, tx_error_fees, tx_error_fees_priority, tx_vote_count, tx_vote_fees, tx_vote_error_count, tx_vote_error_fees, programs, payers, mints, new_mints_fungible_count, new_mints_nonfungible_count, info)
 select 
    --we have to add microseconds to the time because 2 slots can be in the same second but
    --ultimately we want this over time. this logic is flawed if there is more than 1 slot per second
    --on a 100kth slot rollover (it'll reverse the order) but that's unlikely to matter at all
    sd.time + (mod(sd.slot, 100000) * interval '1 microsecond'),
    sd.slot,
    sd.tx_success_count,
    sd.tx_success_fees,
    sd.tx_success_fees_priority,
    sd.tx_error_count,
    sd.tx_error_fees,
    sd.tx_error_fees_priority,
    sd.tx_vote_count,
    sd.tx_vote_fees,
    sd.tx_vote_error_count,
    sd.tx_vote_error_fees,
    array(select (lp.program_id, (p.t).s, (p.t).e)::indexer.type_slot_stats_program_counts
      from (select t
        from unnest(sd.programs, sd.program_success_counts, sd.program_error_counts) t(p, s, e)
      ) p
        inner join indexer.lookup_program lp 
          on lp.program_pubkey = (p.t).p
    ),
    array(select a.account_id
      from unnest(sd.payers) as p
        inner join indexer.lookup_account a
          on a.account_pubkey = p
    ),
    array(select (lm.mint_id, (m.t).s)::indexer.type_slot_stats_mint_counts
      from (select t
        from unnest(sd.mints, sd.mint_new_account_counts) t(m, s)
      ) m
        inner join indexer.lookup_mint lm 
          on lm.mint = (m.t).m
    ),
    sd.new_mints_fungible_count,
    sd.new_mints_nonfungible_count,
    sd.info
 from unnest(slot_data) as sd
 on conflict do nothing;
  END;
$$ LANGUAGE plpgsql;