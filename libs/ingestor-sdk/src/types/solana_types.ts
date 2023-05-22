import type { ParsedTransactionWithMeta } from "@solana/web3.js";

export type Instruction = {
  program: string;
  data: string;
  accounts: string[];
  slot: number;
};

export type Account = {
  key: string;
  lamports: number;
  owner: string;
  executable: boolean;
  rent_epoch: number;
  data: string;
  write_version: number;
  slot: number;
  is_startup: boolean;
};

//transaction is the one from web3.js
export type Transaction = ParsedTransactionWithMeta;
