select 
    time,
	p.program_name,
    m.market_pubkey as market, 
    case when b.symbol is null then substring(b.mint, 1, 4) || '?' else b.symbol end 
        || '/' || 
        case when q.symbol is null then substring(q.mint, 1, 4) || '?' else q.symbol end as symbols, 
	case when f.buy_side then 'BUY' else 'SELL' end as side,
    f.base_qty, 
    f.price, 
    f.taker_fee, 
    f.maker_fee, 
	f.referral_fee,
    taker.account_pubkey as taker, 
    maker.account_pubkey as maker
from indexer.time_clob_fill f
	inner join indexer.lookup_market m
		on f.market_id = m.market_id
	inner join indexer.lookup_account taker
		on f.taker_account_id = taker.account_id
	inner join indexer.lookup_account maker
		on f.maker_account_id = maker.account_id
	inner join indexer.lookup_mint b
		on m.base_mint_id = b.mint_id
	inner join indexer.lookup_mint q
		on m.quote_mint_id = q.mint_id
	inner join indexer.lookup_program p
		on f.program_id = p.program_id
order by time desc
limit 100;




select count(*) from indexer.time_clob_fill
