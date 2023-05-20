import type { Account, Instruction, Transaction } from "./solana_types";

export interface ITransactionMessage {
  transaction: Transaction;
  getAccountsDataBefore(): Promise<Account[]>;
  getAccountsDataAfter(): Promise<Account[]>;
}

export interface IInstructionMessage {
  instruction: Instruction;
  getAccountsDataBefore(): Promise<Account[]>;
  getAccountsDataAfter(): Promise<Account[]>;
}

export interface IAccountMessage {
  account: Account;
}
