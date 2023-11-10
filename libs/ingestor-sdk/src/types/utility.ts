import type { AccountInfo } from "@solana/web3.js";

export abstract class Utility {
  abstract getMintDecimals(mint: string): Promise<number>;
  abstract resolveProgramId(programPubkey: string, programName: string): Promise<number>;
  abstract getMultipleAccounts(keys: string[]): Promise<{
    keys: string[];
    array: AccountInfo<Buffer>[];
  }>;
}
