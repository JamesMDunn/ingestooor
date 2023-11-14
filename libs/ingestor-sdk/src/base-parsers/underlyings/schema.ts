import type { QueryRowFromColumns } from "@lib/ingestor-sdk";

export type MintUnderlyingsColumns = [
  {
    name: "mint_id";
    required: true;
    type: "pubkey";
  },
  {
    name: "platform_program_id";
    required: true;
    type: "pubkey";
  },
  {
    name: "underlyings_mint_ids";
    required: true;
    type: "pubkey[]";
  },
  {
    name: "underlyings_qty_per_one_parents";
    required: true;
    type: "integer[]";
  },
];

export const mintUnderlyingsColumns: MintUnderlyingsColumns = [
  {
    name: "mint_id",
    required: true,
    type: "pubkey",
  },
  {
    name: "platform_program_id",
    required: true,
    type: "pubkey",
  },
  {
    name: "underlyings_mint_ids",
    required: true,
    type: "pubkey[]",
  },
  {
    name: "underlyings_qty_per_one_parents",
    required: true,
    type: "integer[]",
  },
];

export type MintUnderlyingsRow = QueryRowFromColumns<MintUnderlyingsColumns>;

export class MintUnderlyingsSchema {
  tableName = "time_mint_underlyings";
  columns = mintUnderlyingsColumns;
}

export class MintUnderlyingsSchemaRows {
  schema = new MintUnderlyingsSchema();
  constructor(public rows: MintUnderlyingsRow[]) {}
}
