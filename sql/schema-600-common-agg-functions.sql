CREATE EXTENSION intarray SCHEMA indexer;

--an array agg function that contatenates arrays
CREATE AGGREGATE indexer.array_append_agg(anycompatiblearray) (
   SFUNC = pg_catalog.array_cat,
   STYPE = pg_catalog.anycompatiblearray
);

--function to sum 2 indexer.type_slot_stats_program_counts
CREATE OR REPLACE FUNCTION indexer.sum(p1 indexer.type_slot_stats_program_counts, p2 indexer.type_slot_stats_program_counts) 
RETURNS indexer.type_slot_stats_program_counts 
AS $$
begin
    if p1 is null then
        return p2;
    elseif p2 is null then
        return p1;
    elseif p1.program_id = p2.program_id then
        return ROW(
            p1.program_id,
            p1.tx_success_count + p2.tx_success_count,
            p1.tx_error_count + p2.tx_error_count
        );
    else
        raise exception 'programs do not match in sum';
    end if;
end;
$$ LANGUAGE PLPGSQL;

--function to sum 2 indexer.type_slot_stats_program_counts[]
CREATE OR REPLACE FUNCTION indexer.sum(p1 indexer.type_slot_stats_program_counts[], p2 indexer.type_slot_stats_program_counts[]) 
RETURNS indexer.type_slot_stats_program_counts[] 
AS $$
begin
    if p1 is null then
        return p2;
    elseif p2 is null then
        return p1;
    else
        return array(
            select indexer.sum(p1a, p2a)
            from unnest(p1) p1a
                full outer join unnest(p2) p2a
                    on p1a.program_id = p2a.program_id
        );
    end if;
end;
$$ LANGUAGE PLPGSQL;

--an array agg function that sums indexer.type_slot_stats_program_counts[]
CREATE AGGREGATE indexer.sum(indexer.type_slot_stats_program_counts[]) (
   SFUNC = indexer.sum,
   STYPE = indexer.type_slot_stats_program_counts[]
);

--function to sum 2 indexer.type_slot_stats_mint_counts
CREATE OR REPLACE FUNCTION indexer.sum(p1 indexer.type_slot_stats_mint_counts, p2 indexer.type_slot_stats_mint_counts)
RETURNS indexer.type_slot_stats_mint_counts
AS $$
begin
    if p1 is null then
        return p2;
    elseif p2 is null then
        return p1;
    elseif p1.mint_id = p2.mint_id then
        return ROW(
            p1.mint_id,
            p1.new_account_count + p2.new_account_count
        );
    else
        raise exception 'mints do not match in sum';
    end if;
end;
$$ LANGUAGE PLPGSQL;

--function to sum 2 indexer.type_slot_stats_mint_counts[]
CREATE OR REPLACE FUNCTION indexer.sum(p1 indexer.type_slot_stats_mint_counts[], p2 indexer.type_slot_stats_mint_counts[])
RETURNS indexer.type_slot_stats_mint_counts[]
AS $$
begin
    if p1 is null then
        return p2;
    elseif p2 is null then
        return p1;
    else
        return array(
            select indexer.sum(p1a, p2a)
            from unnest(p1) p1a
                full outer join unnest(p2) p2a
                    on p1a.mint_id = p2a.mint_id
        );
    end if;
end;
$$ LANGUAGE PLPGSQL;

--an array agg function that sums indexer.type_slot_stats_mint_counts[]
CREATE AGGREGATE indexer.sum(indexer.type_slot_stats_mint_counts[]) (
   SFUNC = indexer.sum,
   STYPE = indexer.type_slot_stats_mint_counts[]
);