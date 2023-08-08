import type { Account, Instruction, SlotStatistics, Transaction } from "./solana_types";

export type KeyAccountInfo = { key: string; data: Buffer | null | undefined };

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

export interface ISlotStatisticsMessage {
  slotStatistics: SlotStatistics;
}

export interface IAccountMessage {
  account: Account;
}
