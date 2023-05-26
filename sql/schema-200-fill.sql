create table ingestooor.time_clob_fill(
    time timestamp without time zone not null,
    market text,
    taker text,
    maker text,
    quote_qty bigint,
    base_qty bigint,
    market_fee bigint,
    referral_fee bigint
)