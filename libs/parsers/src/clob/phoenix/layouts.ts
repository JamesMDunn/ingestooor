import * as web3 from "@solana/web3.js";
import * as lo from "@solana/buffer-layout";
import * as slo from "@solana/buffer-layout-utils";

export type MarketSizeParams = {
    bidsSize: bigint;
    asksSize: bigint;
    numSeats: bigint;
};
export const marketSizeParamsLayout = lo.struct<MarketSizeParams>(
    [
        slo.u64("bidsSize"),
        slo.u64("asksSize"),
        slo.u64("numSeats"),
    ],
    "MarketSizeParams"
);

export type TokenParams = {
    decimals: number;
    vaultBump: number;
    mintKey: web3.PublicKey;
    vaultKey: web3.PublicKey;
};
export const tokenParamsLayout = lo.struct<TokenParams>(
    [
        lo.u32("decimals"),
        lo.u32("vaultBump"),
        slo.publicKey("mintKey"),
        slo.publicKey("vaultKey"),
    ],
    "MarketSizeParams"
);

export const marketHeaderLayout = lo.struct<MarketHeader>(
    [
        slo.u64("discriminant"),
        slo.u64("status"),
        lo.struct<MarketSizeParams>(marketSizeParamsLayout.fields, "marketSizeParams"),
        lo.struct<TokenParams>(tokenParamsLayout.fields, "baseParams"),
        slo.u64("baseLotSize"),
        lo.struct<TokenParams>(tokenParamsLayout.fields, "quoteParams"),
        slo.u64("quoteLotSize"),
        slo.u64("tickSizeInQuoteAtomsPerBaseUnit"),
        slo.publicKey("authority"),
        slo.publicKey("feeRecipient"),
        slo.u64("marketSequenceNumber"),
        slo.publicKey("successor"),
        lo.u32("rawBaseUnitsPerBaseUnit"),
        lo.u32("padding1"),
        lo.seq(slo.u64(), 32, "padding2"),
    ],
    "MarketHeader"
);
export type MarketHeader = {
    discriminant: bigint;
    status: bigint;
    marketSizeParams: MarketSizeParams;
    baseParams: TokenParams;
    baseLotSize: bigint;
    quoteParams: TokenParams;
    quoteLotSize: bigint;
    tickSizeInQuoteAtomsPerBaseUnit: bigint;
    authority: web3.PublicKey;
    feeRecipient: web3.PublicKey;
    marketSequenceNumber: bigint;
    successor: web3.PublicKey;
    rawBaseUnitsPerBaseUnit: number;
    padding1: number;
    padding2: bigint[] /* size: 32 */;
};

//events

export class PhoenixMarketEvent {};

export class AuditLogHeader extends PhoenixMarketEvent {
    instruction: number;
    sequenceNumber: bigint;
    timestamp: bigint;
    slot: bigint;
    market: web3.PublicKey;
    signer: web3.PublicKey;
    totalEvents: number;
    constructor(args: { instruction: number, sequenceNumber: bigint, timestamp: bigint, slot: bigint, market: web3.PublicKey, signer: web3.PublicKey, totalEvents: number }) {
        super();
        this.instruction = args.instruction;
        this.sequenceNumber = args.sequenceNumber;
        this.timestamp = args.timestamp;
        this.slot = args.slot;
        this.market = args.market;
        this.signer = args.signer;
        this.totalEvents = args.totalEvents;
    }
};
//used in the seq for PhoenixEventsFromInstruction
export const auditLogHeaderLayout = lo.struct<AuditLogHeader>(
    [
        lo.u8("instruction"),
        slo.u64("sequenceNumber"),
        slo.u64("timestamp"),
        slo.u64("slot"),
        slo.publicKey("market"),
        slo.publicKey("signer"),
        lo.u16("totalEvents"),
    ],
);

export class FillEvent extends PhoenixMarketEvent {
    index: number;
    makerId: web3.PublicKey;
    orderSequenceNumber: bigint;
    priceInTicks: bigint;
    baseLotsFilled: bigint;
    baseLotsRemaining: bigint;
    constructor(args: { index: number, makerId: web3.PublicKey, orderSequenceNumber: bigint, priceInTicks: bigint, baseLotsFilled: bigint, baseLotsRemaining: bigint }) {
        super();
        this.index = args.index;
        this.makerId = args.makerId;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.priceInTicks = args.priceInTicks;
        this.baseLotsFilled = args.baseLotsFilled;
        this.baseLotsRemaining = args.baseLotsRemaining;
    }
};
export const fillEventLayout = lo.struct<FillEvent>(
    [
        lo.u16("index"),
        slo.publicKey("makerId"),
        slo.u64("orderSequenceNumber"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsFilled"),
        slo.u64("baseLotsRemaining"),
    ],
);

export class PlaceEvent extends PhoenixMarketEvent {
    index: number;
    orderSequenceNumber: bigint;
    clientOrderId: bigint;
    priceInTicks: bigint;
    baseLotsPlaced: bigint;
    constructor(args: { index: number, orderSequenceNumber: bigint, clientOrderId: bigint, priceInTicks: bigint, baseLotsPlaced: bigint }) {
        super();
        this.index = args.index;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.clientOrderId = args.clientOrderId;
        this.priceInTicks = args.priceInTicks;
        this.baseLotsPlaced = args.baseLotsPlaced;
    }
};
export const placeEventLayout = lo.struct<PlaceEvent>(
    [
        lo.u16("index"),
        slo.u64("orderSequenceNumber"),
        slo.u64("clientOrderId"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsPlaced"),
    ],
);

export class ReduceEvent extends PhoenixMarketEvent {
    index: number;
    orderSequenceNumber: bigint;
    priceInTicks: bigint;
    baseLotsRemoved: bigint;
    baseLotsRemaining: bigint;
    constructor(args: { index: number, orderSequenceNumber: bigint, priceInTicks: bigint, baseLotsRemoved: bigint, baseLotsRemaining: bigint }) {
        super();
        this.index = args.index;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.priceInTicks = args.priceInTicks;
        this.baseLotsRemoved = args.baseLotsRemoved;
        this.baseLotsRemaining = args.baseLotsRemaining;
    }
};
export const reduceEventLayout = lo.struct<ReduceEvent>(
    [
        lo.u16("index"),
        slo.u64("orderSequenceNumber"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsRemoved"),
        slo.u64("baseLotsRemaining"),
    ],
);

export class EvictEvent extends PhoenixMarketEvent {
    index: number;
    makerId: web3.PublicKey;
    orderSequenceNumber: bigint;
    priceInTicks: bigint;
    baseLotsEvicted: bigint;
    constructor(args: { index: number, makerId: web3.PublicKey, orderSequenceNumber: bigint, priceInTicks: bigint, baseLotsEvicted: bigint }) {
        super();
        this.index = args.index;
        this.makerId = args.makerId;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.priceInTicks = args.priceInTicks;
        this.baseLotsEvicted = args.baseLotsEvicted;
    }
};
export const evictEventLayout = lo.struct<EvictEvent>(
    [
        lo.u16("index"),
        slo.publicKey("makerId"),
        slo.u64("orderSequenceNumber"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsEvicted"),
    ],
);

export class FillSummaryEvent extends PhoenixMarketEvent {
    index: number;
    clientOrderId: bigint;
    totalBaseLotsFilled: bigint;
    totalQuoteLotsFilled: bigint;
    totalFeeInQuoteLots: bigint;
    constructor(args: { index: number, clientOrderId: bigint, totalBaseLotsFilled: bigint, totalQuoteLotsFilled: bigint, totalFeeInQuoteLots: bigint }) {
        super();
        this.index = args.index;
        this.clientOrderId = args.clientOrderId;
        this.totalBaseLotsFilled = args.totalBaseLotsFilled;
        this.totalQuoteLotsFilled = args.totalQuoteLotsFilled;
        this.totalFeeInQuoteLots = args.totalFeeInQuoteLots;
    }
};
export const fillSummaryEventLayout = lo.struct<FillSummaryEvent>(
    [
        lo.u16("index"),
        slo.u64("clientOrderId"),
        slo.u64("totalBaseLotsFilled"),
        slo.u64("totalQuoteLotsFilled"),
        slo.u64("totalFeeInQuoteLots"),
    ],
);

export class FeeEvent extends PhoenixMarketEvent {
    index: number;
    feesCollectedInQuoteLots: bigint;
    constructor(args: { index: number, feesCollectedInQuoteLots: bigint }) {
        super();
        this.index = args.index;
        this.feesCollectedInQuoteLots = args.feesCollectedInQuoteLots;
    }
};
export const feeEventLayout = lo.struct<FeeEvent>(
    [
        lo.u16("index"),
        slo.u64("feesCollectedInQuoteLots"),
    ],
);

export class TimeInForceEvent extends PhoenixMarketEvent {
    index: number;
    orderSequenceNumber: bigint;
    lastValidSlot: bigint;
    lastValidUnixTimestampInSeconds: bigint;
    constructor(args: { index: number, orderSequenceNumber: bigint, lastValidSlot: bigint, lastValidUnixTimestampInSeconds: bigint }) {
        super();
        this.index = args.index;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.lastValidSlot = args.lastValidSlot;
        this.lastValidUnixTimestampInSeconds = args.lastValidUnixTimestampInSeconds;
    }
};
export const timeInForceEventLayout = lo.struct<TimeInForceEvent>(
    [
        lo.u16("index"),
        slo.u64("orderSequenceNumber"),
        slo.u64("lastValidSlot"),
        slo.u64("lastValidUnixTimestampInSeconds"),
    ],
);

export class ExpiredOrderEvent extends PhoenixMarketEvent {
    index: number;
    makerId: web3.PublicKey;
    orderSequenceNumber: bigint;
    priceInTicks: bigint;
    baseLotsRemoved: bigint;
    constructor(args: { index: number, makerId: web3.PublicKey, orderSequenceNumber: bigint, priceInTicks: bigint, baseLotsRemoved: bigint }) {
        super();
        this.index = args.index;
        this.makerId = args.makerId;
        this.orderSequenceNumber = args.orderSequenceNumber;
        this.priceInTicks = args.priceInTicks;
        this.baseLotsRemoved = args.baseLotsRemoved;
    }
};
export const expiredOrderEventLayout = lo.struct<ExpiredOrderEvent>(
    [
        lo.u16("index"),
        slo.publicKey("makerId"),
        slo.u64("orderSequenceNumber"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsRemoved"),
    ],
);

//the rest of this is some voodoo magic to make the union work

const phoenixMarketEventUnion = lo.union(lo.u8("discriminant"));
//bind object constructors to the union :mind_blown:
lo.bindConstructorLayout(FillEvent, phoenixMarketEventUnion.addVariant(2, fillEventLayout, "Fill"));
lo.bindConstructorLayout(PlaceEvent, phoenixMarketEventUnion.addVariant(3, placeEventLayout, "Place"));
lo.bindConstructorLayout(ReduceEvent, phoenixMarketEventUnion.addVariant(4, reduceEventLayout, "Reduce"));
lo.bindConstructorLayout(EvictEvent, phoenixMarketEventUnion.addVariant(5, evictEventLayout, "Evict"));
lo.bindConstructorLayout(FillSummaryEvent, phoenixMarketEventUnion.addVariant(6, fillSummaryEventLayout, "FillSummary"));
lo.bindConstructorLayout(FeeEvent, phoenixMarketEventUnion.addVariant(7, feeEventLayout, "Fee"));
lo.bindConstructorLayout(TimeInForceEvent, phoenixMarketEventUnion.addVariant(8, timeInForceEventLayout, "TimeInForce"));
lo.bindConstructorLayout(ExpiredOrderEvent, phoenixMarketEventUnion.addVariant(9, expiredOrderEventLayout, "ExpiredOrder"));

export type PhoenixEventsFromInstruction = {
    header: AuditLogHeader;
    events: PhoenixMarketEvent[];
};
export const phoenixEventsFromInstructionLayout = lo.struct<PhoenixEventsFromInstruction>(
    [
        lo.struct<AuditLogHeader>(auditLogHeaderLayout.fields, "header"),
        //offset is to grab the last field of auditLogHeader "totalEvents"
        lo.seq(phoenixMarketEventUnion, lo.offset(lo.u16(), -2), "events"),
    ]
);