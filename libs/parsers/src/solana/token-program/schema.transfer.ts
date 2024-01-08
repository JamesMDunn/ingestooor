import type { QueryRowFromColumns } from "@lib/ingestor-sdk";

export type TokenTransferColumns = [
  {
    name: "source_pubkey";
    required: false;
    type: "pubkey";
  },
  {
    name: "destination_pubkey";
    required: false;
    type: "pubkey";
  },
  {
    name: "mint_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "amount";
    required: true;
    type: "bigint";
  },
  {
    name: "parent_program";
    required: false;
    type: "pubkey";
  },
  {
    name: "program_id";
    required: false;
    type: "pubkey";
  },
];

export const tokenTransferColumns: TokenTransferColumns = [
  {
    name: "source_pubkey",
    required: false,
    type: "pubkey",
  },
  {
    name: "destination_pubkey",
    required: false,
    type: "pubkey",
  },
  {
    name: "mint_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "amount",
    required: true,
    type: "bigint",
  },
  {
    name: "parent_program",
    required: false,
    type: "pubkey",
  },
  {
    name: "program_id",
    required: false,
    type: "pubkey",
  },
];

export type TokenTransferRow = QueryRowFromColumns<TokenTransferColumns>;

export class TokenTransferSchema {
  tableName = "time_token_transfer";
  columns = tokenTransferColumns;
}

export class TokenTransferSchemaRows {
  schema = new TokenTransferSchema();
  constructor(public rows: TokenTransferRow[]) {}
}
