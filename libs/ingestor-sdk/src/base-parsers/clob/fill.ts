import { ICache, Schema } from "../../types/data";
import { Filter, IParserT } from "../../types/parser";

const TABLE_NAME = "time_amm_swap";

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
  }
];

const swapColumns: ClobFillColumns = [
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
  }
];

export abstract class BaseClobFillParser implements IParserT<ClobFillColumns> {
  constructor(public name: string, public filters: Filter[]) {
    this.schema = { tableName: TABLE_NAME, columns: swapColumns };
  }

  cache?: ICache = undefined;
  schema: Schema<ClobFillColumns>;

  async init(cache: ICache): Promise<void> {
    this.cache = cache;
  }
}