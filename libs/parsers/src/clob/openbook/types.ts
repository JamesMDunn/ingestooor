import { BN, Event } from "@coral-xyz/anchor";
import { IdlEvent } from "@coral-xyz/anchor/dist/cjs/idl";

export type FillEventWrapper = {
    programId: number;
    fillEvent: FillEvent;
}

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
}

export function fromAnchorType(event: Event<IdlEvent, Record<string, never>>): FillEvent {
    return {
        market: (event.data.market as any).toString(),
        openOrders: (event.data.openOrders as any).toString(),
        openOrdersOwner: (event.data.openOrdersOwner as any).toString(),
        bid: event.data.bid as boolean,
        maker: event.data.maker as boolean,
        nativeQtyPaid: BigInt((event.data.nativeQtyPaid as any).toString()),
        nativeQtyReceived: BigInt((event.data.nativeQtyReceived as any).toString()),
        nativeFeeOrRebate: BigInt((event.data.nativeFeeOrRebate as any).toString()),
        feeTier: event.data.feeTier as number,
        referrerRebate: !!event.data.referrerRebate ? BigInt((event.data.referrerRebate as any).toString()) : null,
    }
}

export function parseFillEventWrapper(eventWrapper: string) : FillEventWrapper {
    const data = JSON.parse(eventWrapper);
    return {
        programId: data.programId as number,
        fillEvent: parseFillEvent(data.fillEvent) as FillEvent,
    };
}

export function parseFillEvent(fillEvent: any) : FillEvent {
    return {
        market: fillEvent.market as string,
        openOrders: fillEvent.openOrders as string,
        openOrdersOwner: fillEvent.openOrdersOwner as string,
        bid: fillEvent.bid as boolean,
        maker: fillEvent.maker as boolean,
        nativeQtyPaid: BigInt(fillEvent.nativeQtyPaid as string),
        nativeQtyReceived: BigInt(fillEvent.nativeQtyReceived as string),
        nativeFeeOrRebate: BigInt(fillEvent.nativeFeeOrRebate as string),
        feeTier: fillEvent.feeTier as number,
        referrerRebate: BigInt(fillEvent.referrerRebate as string),
    };
}