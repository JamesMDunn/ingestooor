-- Active: 1692653430923@@tsdb-pre.step.finance@42069@tsdb
--heirarchical caggs, min, hour, daily
--note that these include all payers and programs
--which make them REALLY wide, but allow counts on distinct payers all the way up to daily
--i can see that maybe splitting the wide columns off into their own caggs could
--improve performance, but i'm not sure it's worth the complexity

--minutely
create materialized view indexer.cagg_time_slot_stats_1m
with (timescaledb.continuous)
as
select time_bucket('1 minute', time) AS time_range, 
    count(*) as confirmed_slot_count,
	min(slot) as min_slot,
	max(slot) as max_slot,
	sum(tx_success_count) as tx_success_count,
    sum(tx_success_fees) as tx_success_fees,
    sum(tx_success_fees_priority) as tx_success_fees_priority,
    sum(tx_error_count) as tx_error_count,
    sum(tx_error_fees) as tx_error_fees,
    sum(tx_error_fees_priority) as tx_error_fees_priority,
    sum(tx_vote_count) as tx_vote_count,
    sum(tx_vote_fees) as tx_vote_fees,
    sum(tx_vote_error_count) as tx_vote_error_count,
    sum(tx_vote_error_fees) as tx_vote_error_fees,
	indexer.uniq(indexer.sort(indexer.array_append_agg(t.payers))) as payers,
    indexer.sum(t.programs) as programs,
    indexer.sum(t.mints) as mints,
    sum(new_mints_fungible_count) as new_mints_fungible_count,
    sum(new_mints_nonfungible_count) as new_mints_nonfungible_count    
from indexer.time_slot_stats t
where is_confirmed
group by 1
with no data;

SELECT add_continuous_aggregate_policy('indexer.cagg_time_slot_stats_1m',
    start_offset => INTERVAL '1 day',
    end_offset => null,
    schedule_interval => INTERVAL '1 minute');


--hourly
create materialized view indexer.cagg_time_slot_stats_1h
with (timescaledb.continuous)
as
select time_bucket('1 hour', time_range) AS time_range, 
    sum(confirmed_slot_count) as confirmed_slot_count,
	min(min_slot) as min_slot,
	max(max_slot) as max_slot,
	sum(tx_success_count) as tx_success_count,
    sum(tx_success_fees) as tx_success_fees,
    sum(tx_success_fees_priority) as tx_success_fees_priority,
    sum(tx_error_count) as tx_error_count,
    sum(tx_error_fees) as tx_error_fees,
    sum(tx_error_fees_priority) as tx_error_fees_priority,
    sum(tx_vote_count) as tx_vote_count,
    sum(tx_vote_fees) as tx_vote_fees,
    sum(tx_vote_error_count) as tx_vote_error_count,
    sum(tx_vote_error_fees) as tx_vote_error_fees,
	indexer.uniq(indexer.sort(indexer.array_append_agg(t.payers))) as payers,
    indexer.sum(t.programs) as programs,
    indexer.sum(t.mints) as mints,
    sum(new_mints_fungible_count) as new_mints_fungible_count,
    sum(new_mints_nonfungible_count) as new_mints_nonfungible_count    
from indexer.cagg_time_slot_stats_1m t
group by 1
with no data;

SELECT add_continuous_aggregate_policy('indexer.cagg_time_slot_stats_1h',
    start_offset => INTERVAL '2 days',
    end_offset => null,
    schedule_interval => INTERVAL '10 minutes');


--daily
create materialized view indexer.cagg_time_slot_stats_1d
with (timescaledb.continuous)
as
select time_bucket('1 day', time_range) AS time_range, 
    sum(confirmed_slot_count) as confirmed_slot_count,
	min(min_slot) as min_slot,
	max(max_slot) as max_slot,
	sum(tx_success_count) as tx_success_count,
    sum(tx_success_fees) as tx_success_fees,
    sum(tx_success_fees_priority) as tx_success_fees_priority,
    sum(tx_error_count) as tx_error_count,
    sum(tx_error_fees) as tx_error_fees,
    sum(tx_error_fees_priority) as tx_error_fees_priority,
    sum(tx_vote_count) as tx_vote_count,
    sum(tx_vote_fees) as tx_vote_fees,
    sum(tx_vote_error_count) as tx_vote_error_count,
    sum(tx_vote_error_fees) as tx_vote_error_fees,
	indexer.uniq(indexer.sort(indexer.array_append_agg(t.payers))) as payers,
    indexer.sum(t.programs) as programs,
    indexer.sum(t.mints) as mints,
    sum(new_mints_fungible_count) as new_mints_fungible_count,
    sum(new_mints_nonfungible_count) as new_mints_nonfungible_count    
from indexer.cagg_time_slot_stats_1h t
group by 1
with no data;

SELECT add_continuous_aggregate_policy('indexer.cagg_time_slot_stats_1d',
    start_offset => INTERVAL '5 days',
    end_offset => null,
    schedule_interval => INTERVAL '1 hour');

