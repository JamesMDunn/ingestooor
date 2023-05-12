import type { ParsedInstruction, ParsedTransaction } from "@solana/web3.js";

import type { Account } from "./accounts";

export interface ITransactionMessage {
  transaction: ParsedTransaction;
  getAccountsDataBefore(): Promise<Account[]>;
  getAccountsDataAfter(): Promise<Account[]>;
}

export interface IInstructionMessage {
  instruction: ParsedInstruction;
  getAccountsDataBefore(): Promise<Account[]>;
  getAccountsDataAfter(): Promise<Account[]>;
}

export interface IAccountMessage {
  account: Account;
}
