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
);

export type MarketData = {
  // The raw MarketHeader from the market account
  header: MarketHeader;
  padding: bigint[] /* size: 32 */;
  // The number of base lots per base unit
  baseLotsPerBaseUnit: bigint;
  // Tick size of the market, in quote lots per base unit
  // Note that the header contains tick size in quote atoms per base unit
  quoteLotsPerBaseUnitPerTick: bigint;
  // The next order sequence number of the market
  sequenceNumber: bigint;
  // Taker fee in basis points
  takerFeeBps: bigint;
  // Total fees collected by the market and claimed by fee recipient, in quote lots
  collectedQuoteLotFees: bigint;
  // Total unclaimed fees in the market, in quote lots
  unclaimedQuoteLotFees: bigint;
//   // The bids on the market, sorted from highest to lowest price
//   bids: Array<[OrderId, RestingOrder]>;
//   // The asks on the market, sorted from lowest to highest price
//   asks: Array<[OrderId, RestingOrder]>;
//   // Map from trader pubkey to trader state
//   traders: Map<string, TraderState>;
//   // Map from trader pubkey to trader index
//   traderPubkeyToTraderIndex: Map<string, number>;
//   // Map from trader index to trader pubkey
//   traderIndexToTraderPubkey: Map<number, string>;
}
export const marketDataLayout = lo.struct<MarketData>(
    [
        lo.struct<MarketHeader>(marketHeaderLayout.fields, "header"),
        lo.seq(slo.u64(), 32, "padding"),
        slo.u64("baseLotsPerBaseUnit"),
        slo.u64("quoteLotsPerBaseUnitPerTick"),
        slo.u64("sequenceNumber"),
        slo.u64("takerFeeBps"),
        slo.u64("collectedQuoteLotFees"),
        slo.u64("unclaimedQuoteLotFees"),
    ]
);

//events

export abstract class PhoenixMarketEvent {};

export class AuditLogHeader extends PhoenixMarketEvent {
    constructor(
        public instruction: number, 
        public sequenceNumber: bigint, 
        public timestamp: bigint, 
        public slot: bigint, 
        public market: web3.PublicKey,
        public signer: web3.PublicKey, 
        public totalEvents: number,
    ) { super(); }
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
lo.bindConstructorLayout(AuditLogHeader, auditLogHeaderLayout);

export class FillEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public makerId: web3.PublicKey,
        public orderSequenceNumber: bigint,
        public priceInTicks: bigint,
        public baseLotsFilled: bigint,
        public baseLotsRemaining: bigint,
    ) { super();};
}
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
lo.bindConstructorLayout(FillEvent, fillEventLayout);

export class PlaceEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public orderSequenceNumber: bigint,
        public clientOrderId: bigint,
        public priceInTicks: bigint,
        public baseLotsPlaced: bigint,
    ) { super(); }
};
export const placeEventLayout = lo.struct<PlaceEvent>(
    [
        lo.u16("index"),
        slo.u64("orderSequenceNumber"),
        slo.u128("clientOrderId"),
        slo.u64("priceInTicks"),
        slo.u64("baseLotsPlaced"),
    ],
);
lo.bindConstructorLayout(PlaceEvent, placeEventLayout);

export class ReduceEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public orderSequenceNumber: bigint,
        public priceInTicks: bigint,
        public baseLotsRemoved: bigint,
        public baseLotsRemaining: bigint,
    ) { super(); }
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
lo.bindConstructorLayout(ReduceEvent, reduceEventLayout);

export class EvictEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public makerId: web3.PublicKey,
        public orderSequenceNumber: bigint,
        public priceInTicks: bigint,
        public baseLotsEvicted: bigint,
    ) { super(); }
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
lo.bindConstructorLayout(EvictEvent, evictEventLayout);

export class FillSummaryEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public clientOrderId: bigint,
        public totalBaseLotsFilled: bigint,
        public totalQuoteLotsFilled: bigint,
        public totalFeeInQuoteLots: bigint,
    ) { super(); }
};
export const fillSummaryEventLayout = lo.struct<FillSummaryEvent>(
    [
        lo.u16("index"),
        slo.u128("clientOrderId"),
        slo.u64("totalBaseLotsFilled"),
        slo.u64("totalQuoteLotsFilled"),
        slo.u64("totalFeeInQuoteLots"),
    ],
);
lo.bindConstructorLayout(FillSummaryEvent, fillSummaryEventLayout);

export class FeeEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public feesCollectedInQuoteLots: bigint,
    ) { super(); }
};
export const feeEventLayout = lo.struct<FeeEvent>(
    [
        lo.u16("index"),
        slo.u64("feesCollectedInQuoteLots"),
    ],
);
lo.bindConstructorLayout(FeeEvent, feeEventLayout);

export class TimeInForceEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public orderSequenceNumber: bigint,
        public lastValidSlot: bigint,
        public lastValidUnixTimestampInSeconds: bigint,
    ) { super(); }
};
export const timeInForceEventLayout = lo.struct<TimeInForceEvent>(
    [
        lo.u16("index"),
        slo.u64("orderSequenceNumber"),
        slo.u64("lastValidSlot"),
        slo.u64("lastValidUnixTimestampInSeconds"),
    ],
);
lo.bindConstructorLayout(TimeInForceEvent, timeInForceEventLayout);

export class ExpiredOrderEvent extends PhoenixMarketEvent {
    constructor(
        public index: number,
        public makerId: web3.PublicKey,
        public orderSequenceNumber: bigint,
        public priceInTicks: bigint,
        public baseLotsRemoved: bigint,
    ) { super(); }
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
lo.bindConstructorLayout(ExpiredOrderEvent, expiredOrderEventLayout);

//make the union work
const phoenixMarketEventUnion = lo.union(lo.u8("discriminant"));
phoenixMarketEventUnion.addVariant(2, fillEventLayout, "inner");
phoenixMarketEventUnion.addVariant(3, placeEventLayout, "inner");
phoenixMarketEventUnion.addVariant(4, reduceEventLayout, "inner");
phoenixMarketEventUnion.addVariant(5, evictEventLayout, "inner");
phoenixMarketEventUnion.addVariant(6, fillSummaryEventLayout, "inner");
phoenixMarketEventUnion.addVariant(7, feeEventLayout, "inner");
phoenixMarketEventUnion.addVariant(8, timeInForceEventLayout, "inner");
phoenixMarketEventUnion.addVariant(9, expiredOrderEventLayout, "inner");

//this represents a wrapper around one of the types
export class PhoenixMarketEventRecord {
    constructor(
        public inner: PhoenixMarketEvent,
    ) {}
}
//created to pop out the events from the record that has a nested inner
export class PhoenixEventsFromInstruction {
    public header!: AuditLogHeader;
    private _records!: PhoenixMarketEventRecord[];
    public events!: PhoenixMarketEvent[];
    public count!: number;

    public set records(events: PhoenixMarketEventRecord[]) {
        this._records = events;
        this.events = events.map((event) => event.inner);
    }
    public get records(): PhoenixMarketEventRecord[] { return this._records; }
};
export const phoenixEventsFromInstructionLayout = lo.struct<PhoenixEventsFromInstruction>(
    [
        lo.struct<AuditLogHeader>(auditLogHeaderLayout.fields, "header"),
        //offset is to grab the last field of auditLogHeader "totalEvents"
        lo.seq(phoenixMarketEventUnion, lo.offset(lo.u16("count"), -2), "records"),
    ]
);
lo.bindConstructorLayout(PhoenixEventsFromInstruction, phoenixEventsFromInstructionLayout);