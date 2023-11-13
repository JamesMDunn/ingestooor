import type { PublicKey } from "@solana/web3.js";

export type StringifyPubkeys<T extends object | object[] | null | undefined> = {
  [K in keyof T]: T[K] extends PublicKey
    ? string
    : T[K] extends object | object[] | null | undefined
    ? StringifyPubkeys<T[K]>
    : T[K];
};
