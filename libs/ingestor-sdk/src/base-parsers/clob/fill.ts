import type { QueryRowFromColumns, Schema, SchemaRows } from "../../types/data";

export type ClobFillColumns = [
  {
    name: "market";
    required: true;
    type: "text";
  },
  {
    name: "taker";
    required: true;
    type: "text";
  },
  {
    name: "maker";
    required: true;
    type: "text";
  },
  //relative to taker
  {
    name: "quote_qty",
    required: true,
    type: "number",
  },
  //relative to taker
  {
    name: "base_qty",
    required: true,
    type: "number",
  },
  {
    name: "market_fee",
    required: true,
    type: "number",
  },
  {
    name: "referral_fee",
    required: true,
    type: "number",
  },
];

const clobFillColumns: ClobFillColumns = [
  {
    name: "market",
    required: true,
    type: "text",
  },
  {
    name: "taker",
    required: true,
    type: "text",
  },
  {
    name: "maker",
    required: true,
    type: "text",
  },
  //relative to taker
  {
    name: "quote_qty",
    required: true,
    type: "number",
  },
  //relative to taker
  {
    name: "base_qty",
    required: true,
    type: "number",
  },
  {
    name: "market_fee",
    required: true,
    type: "number",
  },
  {
    name: "referral_fee",
    required: true,
    type: "number",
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