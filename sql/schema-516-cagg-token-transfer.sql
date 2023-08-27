-- Active: 1692981938939@@tsdb.step.finance@42069@tsdb
-- 1m
create materialized view indexer.cagg_token_transfer_1m
with (timescaledb.continuous)
as
select public.time_bucket('1 minute', time) as time_range,
	mint_id,
	parent_program_id is null as is_outer,
	count(*) as total_transfers,
	sum(amount) as total_amount,
	min(amount) as min_amount,
	max(amount) as max_amount
from indexer.time_token_transfer
group by 1, 2, 3
with no data;

select add_continuous_aggregate_policy('indexer.cagg_token_transfer_1m',
    start_offset => INTERVAL '1 day',
    end_offset => null,
    schedule_interval => INTERVAL '1 minute');

-- 1h
create materialized view indexer.cagg_token_transfer_1h
with (timescaledb.continuous)
as
select public.time_bucket('1 hour', time_range) as time_range,
    mint_id,
    is_outer,
    sum(total_transfers) as total_transfers,
    sum(total_amount) as total_amount,
	min(min_amount) as min_amount,
	max(max_amount) as max_amount
from indexer.cagg_token_transfer_1m
group by 1, 2, 3
with no data;

select public.add_continuous_aggregate_policy('indexer.cagg_token_transfer_1h',
    start_offset => INTERVAL '2 days',
    end_offset => null,
    schedule_interval => INTERVAL '10 minutes');

-- 1d
create materialized view indexer.cagg_token_transfer_1d
with (timescaledb.continuous)
as
select public.time_bucket('1 day', time_range) as time_range,
    mint_id,
    is_outer,
    sum(total_transfers) as total_transfers,
    sum(total_amount) as total_amount,
	min(min_amount) as min_amount,
	max(max_amount) as max_amount
from indexer.cagg_token_transfer_1h
group by 1, 2, 3
with no data;

select public.add_continuous_aggregate_policy('indexer.cagg_token_transfer_1d',
    start_offset => INTERVAL '5 days',
    end_offset => null,
    schedule_interval => INTERVAL '1 hour');
