create table ingestooor.time_clob_fill(
    time timestamp without time zone not null,
    protocol smallint,
    protocol_version smallint,
    market text,
    taker text,
    maker text,
    quote_qty decimal,
    base_qty decimal,
    taker_fee decimal,
    maker_fee decimal,
    referrer text,
    referral_fee decimal
)