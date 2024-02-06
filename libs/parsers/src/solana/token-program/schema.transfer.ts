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
    name: "source_balance";
    required: false;
    type: "numeric";
  },
  {
    name: "destination_balance";
    required: false;
    type: "numeric";
  },
  {
    name: "parent_program";
    required: false;
    type: "pubkey";
  },
  {
    name: "spl_version";
    required: false;
    type: "number";
  },
  {
    name: "tx_id";
    required: false;
    type: "text";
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
    name: "source_balance",
    required: false,
    type: "numeric",
  },
  {
    name: "destination_balance",
    required: false,
    type: "numeric",
  },
  {
    name: "parent_program",
    required: false,
    type: "pubkey",
  },
  {
    name: "spl_version",
    required: false,
    type: "number",
  },
  {
    name: "tx_id",
    required: false,
    type: "text",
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
