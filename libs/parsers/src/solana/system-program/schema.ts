import type { QueryRowFromColumns, Schema, SchemaRows } from "@lib/ingestor-sdk";

export type SOLTransferColumns = [
  {
    name: "source_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "destination_pubkey";
    required: true;
    type: "pubkey";
  },
  {
    name: "amount";
    required: true;
    type: "bigint";
  },
  {
    name: "parent_program";
    required: false;
    type: "pubkey";
  },
];

export const solTransferColumns: SOLTransferColumns = [
  {
    name: "source_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "destination_pubkey",
    required: true,
    type: "pubkey",
  },
  {
    name: "amount",
    required: true,
    type: "bigint",
  },
  {
    name: "parent_program",
    required: false,
    type: "pubkey",
  },
];

export type SOLTransferRow = QueryRowFromColumns<SOLTransferColumns>;

export class SOLTransferSchema implements Schema<SOLTransferColumns> {
  tableName = "time_sol_transfer";
  columns = solTransferColumns;
}

export class SOLTransferSchemaRows implements SchemaRows<SOLTransferColumns> {
  schema = new SOLTransferSchema();
  constructor(public rows: SOLTransferRow[]) {}
}
