/* eslint-disable */
// @ts-nocheck

//shamelessly ripped from ob layout https://github.com/openbook-dex/openbook-ts/blob/master/packages/openbook/src/layout.js
//and ob market https://github.com/openbook-dex/openbook-ts/blob/master/packages/openbook/src/market.ts

import { PublicKey } from "@solana/web3.js";
import BN from "bn.js";
import { bits, Blob, blob, Layout, struct, u32 } from "buffer-layout";

export type Market = {
  accountFlags: AccountFlags;
  ownAddress: PublicKey;
  vaultSignerNonce: BN;
  baseMint: PublicKey;
  quoteMint: PublicKey;
  baseVault: PublicKey;
  baseDepositsTotal: BN;
  baseFeesAccrued: BN;
  quoteVault: PublicKey;
  quoteDepositsTotal: BN;
  quoteFeesAccrued: BN;
  quoteDustThreshold: BN;
  requestQueue: PublicKey;
  eventQueue: PublicKey;
  bids: PublicKey;
  asks: PublicKey;
  baseLotSize: BN;
  quoteLotSize: BN;
  feeRateBps: BN;
};
//we just use v1, we dont care about the v2 and v3 fields added at the end
export const marketLayout = struct([
  blob(5),

  accountFlagsLayout("accountFlags"),

  publicKeyLayout("ownAddress"),

  u64("vaultSignerNonce"),

  publicKeyLayout("baseMint"),
  publicKeyLayout("quoteMint"),

  publicKeyLayout("baseVault"),
  u64("baseDepositsTotal"),
  u64("baseFeesAccrued"),

  publicKeyLayout("quoteVault"),
  u64("quoteDepositsTotal"),
  u64("quoteFeesAccrued"),

  u64("quoteDustThreshold"),

  publicKeyLayout("requestQueue"),
  publicKeyLayout("eventQueue"),

  publicKeyLayout("bids"),
  publicKeyLayout("asks"),

  u64("baseLotSize"),
  u64("quoteLotSize"),

  u64("feeRateBps"),

  blob(7),
]);

class PublicKeyLayout extends Blob {
  constructor(property) {
    super(32, property);
  }

  decode(b, offset) {
    return new PublicKey(super.decode(b, offset));
  }

  encode(src, b, offset) {
    return super.encode(src.toBuffer(), b, offset);
  }
}

export function publicKeyLayout(property) {
  return new PublicKeyLayout(property);
}

class BNLayout extends Blob {
  decode(b, offset) {
    return new BN(super.decode(b, offset), 10, "le");
  }

  encode(src, b, offset) {
    return super.encode(src.toArrayLike(Buffer, "le", this.span), b, offset);
  }
}

export function u64(property) {
  return new BNLayout(8, property);
}

export class WideBits extends Layout {
  constructor(property) {
    super(8, property);
    this._lower = bits(u32(), false);
    this._upper = bits(u32(), false);
  }

  addBoolean(property) {
    if (this._lower.fields.length < 32) {
      this._lower.addBoolean(property);
    } else {
      this._upper.addBoolean(property);
    }
  }

  decode(b, offset = 0) {
    const lowerDecoded = this._lower.decode(b, offset);
    const upperDecoded = this._upper.decode(b, offset + this._lower.span);
    return { ...lowerDecoded, ...upperDecoded };
  }

  encode(src, b, offset = 0) {
    return this._lower.encode(src, b, offset) + this._upper.encode(src, b, offset + this._lower.span);
  }
}

export type AccountFlags = {
  initialized: boolean;
  market: boolean;
  openOrders: boolean;
  requestQueue: boolean;
  eventQueue: boolean;
  bids: boolean;
  asks: boolean;
};
export function accountFlagsLayout(property: string) {
  const af = new WideBits(property);
  af.addBoolean("initialized");
  af.addBoolean("market");
  af.addBoolean("openOrders");
  af.addBoolean("requestQueue");
  af.addBoolean("eventQueue");
  af.addBoolean("bids");
  af.addBoolean("asks");
  return af;
}
