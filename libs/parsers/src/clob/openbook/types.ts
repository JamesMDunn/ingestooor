import type { BN, Event } from "@coral-xyz/anchor";
import type { IdlEvent } from "@coral-xyz/anchor/dist/cjs/idl";
import type { PublicKey } from "@solana/web3.js";


export type FillEvent = {
  market: string;
  openOrders: string;
  openOrdersOwner: string;
  bid: boolean;
  maker: boolean;
  nativeQtyPaid: bigint;
  nativeQtyReceived: bigint;
  nativeFeeOrRebate: bigint;
  feeTier: number;
  referrerRebate: bigint | null;
};

export type FillEventStringed = {
  market: string;
  openOrders: string;
  openOrdersOwner: string;
  bid: boolean;
  maker: boolean;
  nativeQtyPaid: string;
  nativeQtyReceived: string;
  nativeFeeOrRebate: string;
  feeTier: number;
  referrerRebate: string | null;
};

export function fromAnchorType(event: Event<IdlEvent, Record<string, never>>): FillEvent {
  return {
    market: (event.data.market as PublicKey).toString(),
    openOrders: (event.data.openOrders as PublicKey).toString(),
    openOrdersOwner: (event.data.openOrdersOwner as PublicKey).toString(),
    bid: event.data.bid as boolean,
    maker: event.data.maker as boolean,
    nativeQtyPaid: BigInt((event.data.nativeQtyPaid as BN).toString()),
    nativeQtyReceived: BigInt((event.data.nativeQtyReceived as BN).toString()),
    nativeFeeOrRebate: BigInt((event.data.nativeFeeOrRebate as BN).toString()),
    feeTier: event.data.feeTier as number,
    referrerRebate: !event.data.referrerRebate
      ? null
      : BigInt((event.data.referrerRebate as BN | null | undefined).toString()),
  };
}

export function parseFillEvent(fillEventString: string): FillEvent {
  const fillEvent = JSON.parse(fillEventString);
  return {
    market: fillEvent.market,
    openOrders: fillEvent.openOrders,
    openOrdersOwner: fillEvent.openOrdersOwner,
    bid: fillEvent.bid,
    maker: fillEvent.maker,
    nativeQtyPaid: BigInt(fillEvent.nativeQtyPaid),
    nativeQtyReceived: BigInt(fillEvent.nativeQtyReceived),
    nativeFeeOrRebate: BigInt(fillEvent.nativeFeeOrRebate),
    feeTier: fillEvent.feeTier,
    referrerRebate: !fillEvent.referrerRebate ? null : BigInt(fillEvent.referrerRebate),
  };
}
