import type { PublicKey } from "@solana/web3.js";

import type { Schema } from "./db";

export type Filter = {
  program: PublicKey;
};

export interface Parser<SchemaType, DataPoints> {
  name: string;
  schema: Schema<SchemaType>;
  process: (tx: unknown) => Promise<DataPoints>;
  getFilters: () => Filter[];
}
