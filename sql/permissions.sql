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
  PASSWORD 'redacted';

grant usage on schema ingestor to step_ingest_writer;
grant select, update, insert on all tables in schema ingestor to step_ingest_writer;
