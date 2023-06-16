CREATE TABLE indexer.lookup_program (
  program_id INTEGER PRIMARY KEY,
  program_pubkey TEXT not null,
  program_name TEXT not null,
  inserted_ts TIMESTAMP WITHOUT TIME ZONE NOT NULL default (now() at time zone 'utc')
);
create unique index on indexer.lookup_program (program_pubkey);

--one time
insert into indexer.lookup_program (program_id, program_pubkey, program_name)
values (1, 'PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY', 'Phoenix');

insert into indexer.lookup_program (program_id, program_pubkey, program_name)
values (2, 'srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX', 'Openbook');

insert into indexer.lookup_program (program_id, program_pubkey, program_name)
values (3, 'BJ3jrUzddfuSrZHXSCxMUUQsjKEyLmuuyZebkcaFp2fg', 'Serum');

insert into indexer.lookup_program (program_id, program_pubkey, program_name)
values (4, 'EUqojwWA2rd19FZrzeBncJsm38Jm1hEhE3zsmX3bRc2o', 'Serum v2');

insert into indexer.lookup_program (program_id, program_pubkey, program_name)
values (5, '9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin', 'Serum v3');