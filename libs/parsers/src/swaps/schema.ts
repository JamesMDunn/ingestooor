import type { QueryRowFromColumns, Schema, SchemaRows } from "@lib/ingestor-sdk";

export type SwapColumns = [
  {
    name: "program_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "authority_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "in_mint";
    required: true;
    type: "pubkey";
  },
  {
    name: "out_mint";
    required: true;
    type: "pubkey";
  },
  {
    name: "in_amount";
    required: true;
    type: "numeric";
  },
  {
    name: "out_amount";
    required: true;
    type: "numeric";
  },
  {
    name: "referring_platform";
    required: false;
    type: "pubkey";
  },
  {
    name: "referral_fee";
    required: false;
    type: "numeric";
  },
  {
    name: "parent_amm_program";
    required: false;
    type: "pubkey";
  },
];

export const swapColumns: SwapColumns = [
  {
    name: "program_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "authority_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "in_mint",
    required: true,
    type: "pubkey",
  },
  {
    name: "out_mint",
    required: true,
    type: "pubkey",
  },
  {
    name: "in_amount",
    required: true,
    type: "numeric",
  },
  {
    name: "out_amount",
    required: true,
    type: "numeric",
  },
  {
    name: "referring_platform",
    required: false,
    type: "pubkey",
  },
  {
    name: "referral_fee",
    required: false,
    type: "numeric",
  },
  {
    name: "parent_amm_program",
    required: false,
    type: "pubkey",
  },
];

export type SwapRow = QueryRowFromColumns<SwapColumns>;

export class SwapSchema implements Schema<SwapColumns> {
  tableName = "time_token_swaps";
  columns = swapColumns;
}

export class SwapSchemaRows implements SchemaRows<SwapColumns> {
  schema = new SwapSchema();
  constructor(public rows: SwapRow[]) {}
}
