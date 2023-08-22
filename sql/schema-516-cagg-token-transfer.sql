-- 1m
create materialized view indexer.cagg_token_transfer_1m
with (timescaledb.continuous)
as
select time_bucket('1 minute', time) as time_range,
sum(case when parent_program_id is null then 1 else 0 end) as outer_transfers,
sum(case when parent_program_id is not null then 1 else 0 end) as inner_transfers,
count(*) as total_transfers
from indexer.time_token_transfer
group by 1
with no data;

select add_continuous_aggregate_policy('indexer.cagg_token_transfer_1m',
    start_offset => INTERVAL '1 day',
    end_offset => null,
    schedule_interval => INTERVAL '1 minute');