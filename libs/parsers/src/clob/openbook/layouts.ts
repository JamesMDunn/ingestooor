//shamelessly ripped from ob layout https://github.com/openbook-dex/openbook-ts/blob/master/packages/openbook/src/layout.js
//and ob market https://github.com/openbook-dex/openbook-ts/blob/master/packages/openbook/src/market.ts

import * as lo from "@solana/buffer-layout";
import * as slo from "@solana/buffer-layout-utils";
import type { PublicKey } from "@solana/web3.js";
//import { bits, Blob, blob, Layout, struct, u32 } from "@solana/buffer-layout";

export type Market = {
  buffer: Uint8Array;
  accountFlags: number;
  ownAddress: PublicKey;
  vaultSignerNonce: bigint;
  baseMint: PublicKey;
  quoteMint: PublicKey;
  baseVault: PublicKey;
  baseDepositsTotal: bigint;
  baseFeesAccrued: bigint;
  quoteVault: PublicKey;
  quoteDepositsTotal: bigint;
  quoteFeesAccrued: bigint;
  quoteDustThreshold: bigint;
  requestQueue: PublicKey;
  eventQueue: PublicKey;
  bids: PublicKey;
  asks: PublicKey;
  baseLotSize: bigint;
  quoteLotSize: bigint;
  feeRateBps: bigint;
};
//we just use v1, we dont care about the v2 and v3 fields added at the end
export const marketLayout = lo.struct<Market>([
  lo.blob(5, "buffer"),

  //account flags we don't really care about so just make a u64
  slo.u64("accountFlags"),

  slo.publicKey("ownAddress"),

  slo.u64("vaultSignerNonce"),

  slo.publicKey("baseMint"),
  slo.publicKey("quoteMint"),

  slo.publicKey("baseVault"),
  slo.u64("baseDepositsTotal"),
  slo.u64("baseFeesAccrued"),

  slo.publicKey("quoteVault"),
  slo.u64("quoteDepositsTotal"),
  slo.u64("quoteFeesAccrued"),

  slo.u64("quoteDustThreshold"),

  slo.publicKey("requestQueue"),
  slo.publicKey("eventQueue"),

  slo.publicKey("bids"),
  slo.publicKey("asks"),

  slo.u64("baseLotSize"),
  slo.u64("quoteLotSize"),

  slo.u64("feeRateBps"),
]);
