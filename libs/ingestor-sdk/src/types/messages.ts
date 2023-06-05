import type { Account, Instruction, Transaction } from "./solana_types";
import * as web3 from "@solana/web3.js";

export type KeyAccountInfo = { account: web3.AccountInfo<Buffer> | null | undefined, key: string }; 

export interface ITransactionMessage {
  transaction: Transaction;
  getAccountsDataBefore(): Promise<KeyAccountInfo[]>;
  getAccountsDataAfter(): Promise<KeyAccountInfo[]>;
}

export interface IInstructionMessage {
  instruction: Instruction;
  getAccountsDataBefore(): Promise<KeyAccountInfo[]>;
  getAccountsDataAfter(): Promise<KeyAccountInfo[]>;
}

export interface IAccountMessage {
  account: Account;
}
