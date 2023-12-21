import type { QueryRowFromColumns } from "@lib/ingestor-sdk";

export type TokenMissingOwnerColumns = [
  {
    name: "owner_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "signature";
    required: true;
    type: "text";
  },
];

export const tokenMissingOwnerColumns: TokenMissingOwnerColumns = [
  {
    name: "owner_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "signature",
    required: true,
    type: "text",
  },
];

export type TokenMissingOwnerRow = QueryRowFromColumns<TokenMissingOwnerColumns>;

export class TokenMissingOwnerSchema {
  tableName = "wallet_incoming_token_without_owner";
  columns = tokenMissingOwnerColumns;
}

export class TokenMissingOwnerSchemaRows {
  schema = new TokenMissingOwnerSchema();
  constructor(public rows: TokenMissingOwnerRow[]) {}
}
