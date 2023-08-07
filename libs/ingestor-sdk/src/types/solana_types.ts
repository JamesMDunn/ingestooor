import type { ParsedTransactionWithMeta } from "@solana/web3.js";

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

//transaction is the one from web3.js
export type Transaction = ParsedTransactionWithMeta & WithDatum;

export type SlotStatistics = {
  blockTime: number;
  slot: number;
  txSuccessCount: number;
  txSuccessFees: number;
  txSuccessFeesPriority: number;
  txErrorCount: number;
  txErrorFees: number;
  txErrorFeesPriority: number;
  txVoteCount: number
  txVoteFees: number
  txVoteErrorCount: number;
  txVoteErrorFees: number;

  programs: Record<string, ProgramStatistics>;
  payers: string[];
  newTokenAccountCount: Record<string, number>;

  newMintsFungibleCount: number;
  newMintsNonFungibleCount: number;

  info: string[];
}

export type ProgramStatistics = {
  successCount: number;
  errorCount: number;
}