import type { ParsedInstruction, PartiallyDecodedInstruction } from "@solana/web3.js";

import type { StringifyPubkeys } from "../utils/types";
import type { Account, InnerIxWithIndex, Instruction, SlotStatistics, Transaction } from "./solana_types";

/**
 * Returned by `ITransactionMessage.getFlattenedInstructions()`
 */
export type FlattenedIxUnion = StringifyPubkeys<PartiallyDecodedInstruction | ParsedInstruction> | InnerIxWithIndex;

export type KeyAccountInfo = { key: string; data: Buffer | null | undefined };

export interface ITransactionMessage {
  transaction: Transaction;
  getAccountsDataBefore(): Promise<KeyAccountInfo[]>;
  getAccountsDataAfter(): Promise<KeyAccountInfo[]>;
  getAccountDataBefore(key: string): Promise<Buffer | null | undefined>;
  getAccountDataAfter(key: string): Promise<Buffer | null | undefined>;
  /**
   * Returns all instructions in a single array, both inner and outer. (Inners will have their parent index in their data)
   */
  getFlattenedInstructions(): FlattenedIxUnion[];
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
