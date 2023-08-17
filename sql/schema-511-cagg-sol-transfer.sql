-- 1m
create materialized view indexer.cagg_sol_transfer_1m
with (timescaledb.continuous)
as
select time_bucket('1 minute', time) as time_range,
sum(case when parent_program_id is null then 1 else 0 end) as outer_transfers,
sum(case when parent_program_id is not null then 1 else 0 end) as inner_transfers,
sum(case when parent_program_id is null then amount else 0 end) as outer_amount,
sum(case when parent_program_id is not null then amount else 0 end) as inner_amount,
count(*) as total_transfers,
sum(amount) as total_amount
from indexer.time_sol_transfer
group by 1
with no data;

select add_continuous_aggregate_policy('indexer.cagg_sol_transfer_1m',
    start_offset => INTERVAL '1 day',
    end_offset => null,
    schedule_interval => INTERVAL '1 minute');

-- 1h
create materialized view indexer.cagg_sol_transfer_1h
with (timescaledb.continuous)
as
select time_bucket('1 hour', time_range) as time_range,
sum(outer_transfers) as outer_transfers,
sum(inner_transfers) as inner_transfers,
sum(outer_amount) as outer_amount,
sum(inner_amount) as inner_amount,
sum(total_transfers) as total_transfers,
sum(total_amount) as total_amount
from indexer.cagg_sol_transfer_1m
group by 1
with no data;

select add_continuous_aggregate_policy('indexer.cagg_sol_transfer_1h',
    start_offset => INTERVAL '2 days',
    end_offset => null,
    schedule_interval => INTERVAL '10 minutes');

-- 1d
create materialized view indexer.cagg_sol_transfer_1d
with (timescaledb.continuous)
as
select time_bucket('1 day', time_range) as time_range,
sum(outer_transfers) as outer_transfers,
sum(inner_transfers) as inner_transfers,
sum(outer_amount) as outer_amount,
sum(inner_amount) as inner_amount,
sum(total_transfers) as total_transfers,
sum(total_amount) as total_amount
from indexer.cagg_sol_transfer_1h
group by 1
with no data;

select add_continuous_aggregate_policy('indexer.cagg_sol_transfer_1d',
    start_offset => INTERVAL '5 days',
    end_offset => null,
    schedule_interval => INTERVAL '1 hour');

