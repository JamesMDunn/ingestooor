CREATE TABLE indexer.lookup_program (
  program_id serial PRIMARY KEY,
  program_pubkey TEXT not null,
  program_name TEXT null,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on indexer.lookup_program (program_pubkey);

alter table indexer.lookup_program
add column group_name text,
add column display_priority smallint not null default 0;

--priority
--0 unknown
--10 system (except native staking)
--20 native staking
--30 spl
--50 known protocol

update indexer.lookup_program 
set display_priority = 50
where program_name is not null;

update indexer.lookup_program
set display_priority = 10, group_name = 'Solana'
where program_pubkey like '%111111111111';

update indexer.lookup_program
set display_priority = 20, group_name = 'Native Stake'
where program_pubkey = 'Stake11111111111111111111111111111111111111';

update indexer.lookup_program
set display_priority = 30, group_name = 'SPL'
where program_pubkey in (
	'TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb',
	'TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA',
	'ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL',
	'TkupDoNseygccBCjSsrSpMccjwHfTYwcrjpnDSrFDhC',
	'MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr',
	'Feat1YXHhH6t1juaWF74WLcfv4XoNocjXA6sPWHNgAse',
	'LendZqTs7gn5CTSJU1jWKhKuVpjJGom45nnwPb2AMTi',
	'Memo1UhkJRfHyvLMcVucJwxXeuD728EqVDDwQDxFMNo',
	'GovER5Lthms3bLBqWub97yVrMmEogzX7xNjdXpPPCVZw'
);

update indexer.lookup_program 
set program_name = trim(program_name);

update indexer.lookup_program 
set group_name = case 
	when program_name like 'Star Atlas%' then 'Star Atlas' 
	when program_name like 'Magic Eden%' then 'Magic Eden' 
	when program_name like '% Solana%' then regexp_replace(program_name, '(.*) Solana.*', '\1 Solana') 
	when program_name similar to '% Finance%' then regexp_replace(program_name, '(.*) Finance.*', '\1 Finance') 
	when program_name like 'NFT%' then program_name
	when program_name like 'Famous Fox Federation%' then 'Famous Fox'
	when program_name like 'Name Service%' then 'Name Service'
	when program_name like '01 Exchange%' then '01 Exchange'
	when program_name like 'Token Vault%' then 'Token Vault'
	when program_name like 'Exchange Art%' then 'Exchange Art'
	when program_name like 'Stake Pool' then 'Stake Pool' else
	regexp_replace(program_name, '\s.*', '') end
where program_name is not null and display_priority = 50;
