import type { QueryRowFromColumns, Schema, SchemaRows } from "../../types/data";

export type ClobFillColumns = [
  {
    name: "protocol";
    required: true;
    type: "smallint";
  },
  {
    name: "protocol_version";
    required: true;
    type: "smallint";
  },
  {
    name: "market";
    required: true;
    type: "pubkey";
  },
  {
    name: "taker";
    required: true;
    type: "pubkey";
  },
  {
    name: "maker";
    required: true;
    type: "pubkey";
  },
  //relative to taker
  {
    name: "quote_qty";
    required: true;
    type: "decimal";
  },
  //relative to taker
  {
    name: "base_qty";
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
  //todo: include these?
  {
    name: "referrer";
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
    name: "protocol",
    required: true,
    type: "smallint",
  },
  {
    name: "protocol_version",
    required: true,
    type: "smallint",
  },
  {
    name: "market",
    required: true,
    type: "pubkey",
  },
  {
    name: "taker",
    required: true,
    type: "pubkey",
  },
  {
    name: "maker",
    required: true,
    type: "pubkey",
  },
  //relative to taker
  {
    name: "quote_qty",
    required: true,
    type: "decimal",
  },
  //relative to taker
  {
    name: "base_qty",
    required: true,
    type: "decimal",
  },
  //all fees are in quote units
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
    name: "referrer",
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
  columns = clobFillColumns 
};

export class ClobFillSchemaRows implements SchemaRows<ClobFillColumns> {
  schema = new ClobFillSchema();
  constructor(public rows: ClobFillRow[]) {}
}