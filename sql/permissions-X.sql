--when deployed, this just uses the indexer login

create role step_admin;
grant step_admin to postgres;

ALTER DEFAULT PRIVILEGES for role step_admin GRANT ALL PRIVILEGES ON tables TO step_admin;
ALTER DEFAULT PRIVILEGES for role step_admin GRANT ALL PRIVILEGES ON sequences TO step_admin;
ALTER DEFAULT PRIVILEGES for role step_admin GRANT ALL PRIVILEGES ON routines TO step_admin;
ALTER DEFAULT PRIVILEGES for role step_admin GRANT ALL PRIVILEGES ON types TO step_admin;
ALTER DEFAULT PRIVILEGES for role step_admin GRANT ALL PRIVILEGES ON schemas TO step_admin;

--our user, the writer
CREATE ROLE step_ingest_writer WITH
  LOGIN
  INHERIT
  NOCREATEDB
  NOCREATEROLE
  NOREPLICATION
  PASSWORD 'local_testing';

--permissions for existing objects
grant usage on schema indexer to step_ingest_writer;

grant select, usage on all sequences in schema indexer to step_ingest_writer;
grant select, update, insert on all tables in schema indexer to step_ingest_writer;
grant execute on all routines in schema indexer to step_ingest_writer;

grant select, update, insert on all tables in schema indexer to step_ingest_writer;
grant select, usage on all sequences in schema indexer to step_ingest_writer;

--default permissions for new objects
ALTER DEFAULT PRIVILEGES IN SCHEMA indexer GRANT SELECT, update, INSERT ON TABLES TO step_ingest_writer;
ALTER DEFAULT PRIVILEGES IN SCHEMA indexer GRANT USAGE, SELECT ON SEQUENCES TO step_ingest_writer;
ALTER DEFAULT PRIVILEGES IN SCHEMA indexer GRANT execute ON routines TO step_ingest_writer;
