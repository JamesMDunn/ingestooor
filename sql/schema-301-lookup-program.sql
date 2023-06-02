CREATE TABLE ingestooor.lookup_program (
  program_id SERIAL PRIMARY KEY,
  program_pubkey TEXT not null,
  program_name TEXT not null,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on indexer.lookup_program (program_pubkey);
