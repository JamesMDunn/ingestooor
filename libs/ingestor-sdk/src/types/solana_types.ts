import type {
  ParsedInstruction,
  ParsedTransactionWithMeta,
  PartiallyDecodedInstruction,
  TokenBalance,
} from "@solana/web3.js";

import type { StringifyPubkeys } from "../utils/types";

export type BorshDecodedInstruction<T> = {
  name: string;
  data: T;
};

export type InnerIxWithIndex = StringifyPubkeys<PartiallyDecodedInstruction | ParsedInstruction> & {
  index: number;
  /**
   * TODO: Add this directly to the txn message type
   */
  stackHeight: number;
};

export type Instruction = {
  program: string;
  data: string;
  accounts: string[];
  slot: number;

  //this is not actually sent in this message currently
  //todo get this field!
  blockTime: number;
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

  //this is not actually sent in this message currently
  //todo get this field!
  blockTime: number;
};

type WithDatum = {
  meta: {
    preDatum: string[];
    postDatum: string[];
  };
};

export type ParsedTransactionWithMetaPubkeyString = StringifyPubkeys<ParsedTransactionWithMeta>;

//transaction is the one from web3.js
export type Transaction = ParsedTransactionWithMetaPubkeyString & WithDatum;

export type SlotStatistics = {
  blockTime: number;
  slot: number;
  txSuccess: number;
  txSuccessFees: number;
  txSuccessFeesPriority: number;
  txErr: number;
  txErrFees: number;
  txErrFeesPriority: number;
  txVote: number;
  txVoteFees: number;
  txVoteErr: number;
  txVoteErrFees: number;

  programs: Record<string, ProgramStatistics>;
  payers: string[];
  newTokenAccounts: Record<string, number>;

  mintsFungibleNew: number;
  mintsNonfungibleNew: number;

  info: string[];
};

export type ProgramStatistics = {
  success: number;
  failed: number;
};

export type WithParentProgramId<T extends object> = T & {
  parentProgramId: string;
};

// Solana's TokenBalance doesn't include programId, so we added it here manually
export interface TokenBalanceWithProgram extends TokenBalance {
  programId: string;
}
