import type { QueryRowFromColumns, Schema, SchemaRows } from "../../types/data";

export type ClobFillColumns = [
  {
    name: "program_id";
    required: true;
    type: "smallint";
  },
  {
    name: "market_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "base_mint_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "quote_mint_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "taker_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "maker_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "buy_side";
    required: true;
    type: "boolean";
  },
  {
    name: "base_qty";
    required: true;
    type: "decimal";
  },
  {
    name: "price";
    required: true;
    type: "decimal";
  },
  //all fees are in quote units
  {
    name: "taker_fee";
    required: true;
    type: "decimal";
  },
  {
    name: "maker_fee";
    required: true;
    type: "decimal";
  },
  {
    name: "referrer_pubkey";
    required: false;
    type: "pubkey";
  },
  {
    name: "referral_fee";
    required: true;
    type: "decimal";
  },
];

const clobFillColumns: ClobFillColumns = [
  {
    name: "program_id",
    required: true,
    type: "smallint",
  },
  {
    name: "market_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "base_mint_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "quote_mint_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "taker_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "maker_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "buy_side",
    required: true,
    type: "boolean",
  },
  {
    name: "base_qty",
    required: true,
    type: "decimal",
  },
  {
    name: "price",
    required: true,
    type: "decimal",
  },
  {
    name: "taker_fee",
    required: true,
    type: "decimal",
  },
  {
    name: "maker_fee",
    required: true,
    type: "decimal",
  },
  {
    name: "referrer_pubkey",
    required: false,
    type: "pubkey",
  },
  {
    name: "referral_fee",
    required: true,
    type: "decimal",
  },
];

export type ClobFillRow = QueryRowFromColumns<ClobFillColumns>;

export class ClobFillSchema implements Schema<ClobFillColumns> {
  tableName = "time_clob_fill";
  columns = clobFillColumns;
}

export class ClobFillSchemaRows implements SchemaRows<ClobFillColumns> {
  schema = new ClobFillSchema();
  constructor(public rows: ClobFillRow[]) {}
}
