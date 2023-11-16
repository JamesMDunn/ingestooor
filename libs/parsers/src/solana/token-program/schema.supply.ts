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
];

export type TokenSupplyRow = QueryRowFromColumns<TokenSupplyColumns>;

export class TokenSupplySchema implements Schema<TokenSupplyColumns> {
  tableName = "time_mint_pricing";
  columns = tokenSupplyColumns;
  insertProcName = "indexer.fn_insert_time_mint_pricing_supply";
}

export class TokenSupplySchemaRows {
  schema = new TokenSupplySchema();
  constructor(public rows: TokenSupplyRow[]) {}
}
