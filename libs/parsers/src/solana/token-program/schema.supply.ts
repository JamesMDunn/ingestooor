import type { QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";

export type TokenSupplyColumns = [
  {
    name: "mint";
    required: true;
    type: "pubkey";
  },
  {
    name: "total_supply";
    required: true;
    type: "bigint";
  },
  {
    name: "circulating_supply";
    required: false;
    type: "bigint";
  },
  {
    name: "spl_version";
    required: false;
    type: "number";
  },
];

export const tokenSupplyColumns: TokenSupplyColumns = [
  {
    name: "mint",
    required: true,
    type: "pubkey",
  },
  {
    name: "total_supply",
    required: true,
    type: "bigint",
  },
  {
    name: "circulating_supply",
    required: false,
    type: "bigint",
  },
  {
    name: "spl_version",
    required: false,
    type: "number",
  },
];

export type TokenSupplyRow = QueryRowFromColumns<TokenSupplyColumns>;

export class TokenSupplySchema implements Schema<TokenSupplyColumns> {
  tableName = "time_mint_supply";
  columns = tokenSupplyColumns;
}

export class TokenSupplySchemaRows {
  schema = new TokenSupplySchema();
  constructor(public rows: TokenSupplyRow[]) {}
}
