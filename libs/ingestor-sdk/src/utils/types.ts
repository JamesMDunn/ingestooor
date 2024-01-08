import type { PublicKey, TokenBalance } from "@solana/web3.js";

/**
 * this type is used to correct the transaction data coming from geyser
 * native web3.js would convert pubkeys to PublicKey type, but in our case
 * they are strings
 */
export type StringifyPubkeys<T extends object | object[] | null | undefined> = {
  [K in keyof T]: T[K] extends PublicKey
    ? string
    : T[K] extends object | object[] | null | undefined
    ? StringifyPubkeys<T[K]>
    : T[K];
};

export interface TokenBalanceWithProgram extends TokenBalance {
  programId: string;
}
