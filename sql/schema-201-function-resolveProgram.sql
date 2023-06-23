CREATE OR REPLACE function indexer.resolve_program (program_pubkey_in text, program_name_in text) returns integer AS $$ 
  DECLARE program_id_out integer;
  BEGIN

  insert into indexer.lookup_program(program_pubkey, program_name)
  values ($1, $2)
  on conflict do nothing;

  select program_id into program_id_out
  from indexer.lookup_program
  where program_pubkey = $1;
  
  return program_id_out;

  END;
$$ LANGUAGE plpgsql;