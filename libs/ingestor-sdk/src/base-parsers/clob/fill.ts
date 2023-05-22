import type { Schema } from "../../types/data";
import type { IParserT } from "../../types/parser";
import { BaseParser } from "../../types/parser";

const TABLE_NAME = "time_clob_fill";

export type ClobFillColumns = [
  {
    name: "market";
    required: true;
    type: "text";
  },
  {
    name: "quoteMint";
    required: true;
    type: "text";
  },
  {
    name: "baseMint";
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
    name: "quoteQty";
    required: true;
    type: "number";
  },
  //relative to taker
  {
    name: "baseQty";
    required: true;
    type: "number";
  },
  {
    name: "marketFee";
    required: true;
    type: "number";
  },
  {
    name: "referralFee";
    required: true;
    type: "number";
  },
];

const clobFillColumns: ClobFillColumns = [
  {
    name: "market",
    required: true,
    type: "text",
  },
  {
    name: "quoteMint",
    required: true,
    type: "text",
  },
  {
    name: "baseMint",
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
    name: "quoteQty",
    required: true,
    type: "number",
  },
  //relative to taker
  {
    name: "baseQty",
    required: true,
    type: "number",
  },
  {
    name: "marketFee",
    required: true,
    type: "number",
  },
  {
    name: "referralFee",
    required: true,
    type: "number",
  },
];

export abstract class BaseClobFillParser extends BaseParser implements IParserT<ClobFillColumns> {
  schema: Schema<ClobFillColumns> = { tableName: TABLE_NAME, columns: clobFillColumns };
}
