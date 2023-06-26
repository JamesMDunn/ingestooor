import type * as web3 from "@solana/web3.js";

import type { Account, Instruction, Transaction } from "./solana_types";

export type KeyAccountInfo = { key: string, data: Buffer | null | undefined };

export interface ITransactionMessage {
  transaction: Transaction;
  getAccountsDataBefore(): Promise<KeyAccountInfo[]>;
  getAccountsDataAfter(): Promise<KeyAccountInfo[]>;
  getAccountDataBefore(key: string): Promise<Buffer | null | undefined>;
  getAccountDataAfter(key: string): Promise<Buffer | null | undefined>;
}

export interface IInstructionMessage {
  instruction: Instruction;
  getAccountsDataBefore(): Promise<KeyAccountInfo[]>;
  getAccountsDataAfter(): Promise<KeyAccountInfo[]>;
  getAccountDataBefore(key: string): Promise<Buffer | null | undefined>;
  getAccountDataAfter(key: string): Promise<Buffer | null | undefined>;
}

export interface IAccountMessage {
  account: Account;
}
