//https://github.com/Ellipsis-Labs/phoenix-sdk/blob/master/typescript/phoenix-sdk/src/types/AuditLogHeader.ts

import * as beet from "@metaplex-foundation/beet";
import * as web3 from "@solana/web3.js";
import * as beetSolana from "@metaplex-foundation/beet-solana";


export type AuditLogHeader = {
  instruction: number;
  sequenceNumber: beet.bignum;
  timestamp: beet.bignum;
  slot: beet.bignum;
  market: web3.PublicKey;
  signer: web3.PublicKey;
  totalEvents: number;
};

export const auditLogHeaderBeet = new beet.BeetArgsStruct<AuditLogHeader>(
  [
    ["instruction", beet.u8],
    ["sequenceNumber", beet.u64],
    ["timestamp", beet.i64],
    ["slot", beet.u64],
    ["market", beetSolana.publicKey],
    ["signer", beetSolana.publicKey],
    ["totalEvents", beet.u16],
  ],
  "AuditLogHeader"
);


export type FillEvent = {
  index: number;
  makerId: web3.PublicKey;
  orderSequenceNumber: beet.bignum;
  priceInTicks: beet.bignum;
  baseLotsFilled: beet.bignum;
  baseLotsRemaining: beet.bignum;
};

export const fillEventBeet = new beet.BeetArgsStruct<FillEvent>(
  [
    ["index", beet.u16],
    ["makerId", beetSolana.publicKey],
    ["orderSequenceNumber", beet.u64],
    ["priceInTicks", beet.u64],
    ["baseLotsFilled", beet.u64],
    ["baseLotsRemaining", beet.u64],
  ],
  "FillEvent"
);

export type FillSummaryEvent = {
  index: number;
  clientOrderId: beet.bignum;
  totalBaseLotsFilled: beet.bignum;
  totalQuoteLotsFilled: beet.bignum;
  totalFeeInQuoteLots: beet.bignum;
};

export const fillSummaryEventBeet = new beet.BeetArgsStruct<FillSummaryEvent>(
  [
    ["index", beet.u16],
    ["clientOrderId", beet.u128],
    ["totalBaseLotsFilled", beet.u64],
    ["totalQuoteLotsFilled", beet.u64],
    ["totalFeeInQuoteLots", beet.u64],
  ],
  "FillSummaryEvent"
);

export type PlaceEvent = {
  index: number;
  orderSequenceNumber: beet.bignum;
  clientOrderId: beet.bignum;
  priceInTicks: beet.bignum;
  baseLotsPlaced: beet.bignum;
};

export const placeEventBeet = new beet.BeetArgsStruct<PlaceEvent>(
  [
    ["index", beet.u16],
    ["orderSequenceNumber", beet.u64],
    ["clientOrderId", beet.u128],
    ["priceInTicks", beet.u64],
    ["baseLotsPlaced", beet.u64],
  ],
  "PlaceEvent"
);

export type ReduceEvent = {
  index: number;
  orderSequenceNumber: beet.bignum;
  priceInTicks: beet.bignum;
  baseLotsRemoved: beet.bignum;
  baseLotsRemaining: beet.bignum;
};

export const reduceEventBeet = new beet.BeetArgsStruct<ReduceEvent>(
  [
    ["index", beet.u16],
    ["orderSequenceNumber", beet.u64],
    ["priceInTicks", beet.u64],
    ["baseLotsRemoved", beet.u64],
    ["baseLotsRemaining", beet.u64],
  ],
  "ReduceEvent"
);

export type TimeInForceEvent = {
  index: number;
  orderSequenceNumber: beet.bignum;
  lastValidSlot: beet.bignum;
  lastValidUnixTimestampInSeconds: beet.bignum;
};

export const timeInForceEventBeet = new beet.BeetArgsStruct<TimeInForceEvent>(
  [
    ["index", beet.u16],
    ["orderSequenceNumber", beet.u64],
    ["lastValidSlot", beet.u64],
    ["lastValidUnixTimestampInSeconds", beet.u64],
  ],
  "TimeInForceEvent"
);

export type EvictEvent = {
  index: number;
  makerId: web3.PublicKey;
  orderSequenceNumber: beet.bignum;
  priceInTicks: beet.bignum;
  baseLotsEvicted: beet.bignum;
};

export const evictEventBeet = new beet.BeetArgsStruct<EvictEvent>(
  [
    ["index", beet.u16],
    ["makerId", beetSolana.publicKey],
    ["orderSequenceNumber", beet.u64],
    ["priceInTicks", beet.u64],
    ["baseLotsEvicted", beet.u64],
  ],
  "EvictEvent"
);

export type FeeEvent = {
  index: number;
  feesCollectedInQuoteLots: beet.bignum;
};

export const feeEventBeet = new beet.BeetArgsStruct<FeeEvent>(
  [
    ["index", beet.u16],
    ["feesCollectedInQuoteLots", beet.u64],
  ],
  "FeeEvent"
);

export type ExpiredOrderEvent = {
  index: number;
  makerId: web3.PublicKey;
  orderSequenceNumber: beet.bignum;
  priceInTicks: beet.bignum;
  baseLotsRemoved: beet.bignum;
};

export const expiredOrderEventBeet = new beet.BeetArgsStruct<ExpiredOrderEvent>(
  [
    ["index", beet.u16],
    ["makerId", beetSolana.publicKey],
    ["orderSequenceNumber", beet.u64],
    ["priceInTicks", beet.u64],
    ["baseLotsRemoved", beet.u64],
  ],
  "ExpiredOrderEvent"
);

export type PhoenixMarketEventRecord = {
  Uninitialized: void /* scalar variant */;
  Header: { fields: [AuditLogHeader] };
  Fill: { fields: [FillEvent] };
  Place: { fields: [PlaceEvent] };
  Reduce: { fields: [ReduceEvent] };
  Evict: { fields: [EvictEvent] };
  FillSummary: { fields: [FillSummaryEvent] };
  Fee: { fields: [FeeEvent] };
  TimeInForce: { fields: [TimeInForceEvent] };
  ExpiredOrder: { fields: [ExpiredOrderEvent] };
};

export type PhoenixMarketEvent =
  beet.DataEnumKeyAsKind<PhoenixMarketEventRecord>;

export const isPhoenixMarketEventUninitialized = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Uninitialized" } =>
  x.__kind === "Uninitialized";
export const isPhoenixMarketEventHeader = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Header" } => x.__kind === "Header";
export const isPhoenixMarketEventFill = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Fill" } => x.__kind === "Fill";
export const isPhoenixMarketEventPlace = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Place" } => x.__kind === "Place";
export const isPhoenixMarketEventReduce = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Reduce" } => x.__kind === "Reduce";
export const isPhoenixMarketEventEvict = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Evict" } => x.__kind === "Evict";
export const isPhoenixMarketEventFillSummary = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "FillSummary" } =>
  x.__kind === "FillSummary";
export const isPhoenixMarketEventFee = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "Fee" } => x.__kind === "Fee";
export const isPhoenixMarketEventTimeInForce = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "TimeInForce" } =>
  x.__kind === "TimeInForce";
export const isPhoenixMarketEventExpiredOrder = (
  x: PhoenixMarketEvent
): x is PhoenixMarketEvent & { __kind: "ExpiredOrder" } =>
  x.__kind === "ExpiredOrder";

export const phoenixMarketEventBeet = beet.dataEnum<PhoenixMarketEventRecord>([
  ["Uninitialized", beet.unit],
  [
    "Header",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Header"]>(
      [["fields", beet.fixedSizeTuple([auditLogHeaderBeet])]],
      'PhoenixMarketEventRecord["Header"]'
    ),
  ],
  [
    "Fill",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Fill"]>(
      [["fields", beet.fixedSizeTuple([fillEventBeet])]],
      'PhoenixMarketEventRecord["Fill"]'
    ),
  ],
  [
    "Place",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Place"]>(
      [["fields", beet.fixedSizeTuple([placeEventBeet])]],
      'PhoenixMarketEventRecord["Place"]'
    ),
  ],
  [
    "Reduce",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Reduce"]>(
      [["fields", beet.fixedSizeTuple([reduceEventBeet])]],
      'PhoenixMarketEventRecord["Reduce"]'
    ),
  ],
  [
    "Evict",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Evict"]>(
      [["fields", beet.fixedSizeTuple([evictEventBeet])]],
      'PhoenixMarketEventRecord["Evict"]'
    ),
  ],
  [
    "FillSummary",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["FillSummary"]>(
      [["fields", beet.fixedSizeTuple([fillSummaryEventBeet])]],
      'PhoenixMarketEventRecord["FillSummary"]'
    ),
  ],
  [
    "Fee",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["Fee"]>(
      [["fields", beet.fixedSizeTuple([feeEventBeet])]],
      'PhoenixMarketEventRecord["Fee"]'
    ),
  ],
  [
    "TimeInForce",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["TimeInForce"]>(
      [["fields", beet.fixedSizeTuple([timeInForceEventBeet])]],
      'PhoenixMarketEventRecord["TimeInForce"]'
    ),
  ],
  [
    "ExpiredOrder",
    new beet.BeetArgsStruct<PhoenixMarketEventRecord["ExpiredOrder"]>(
      [["fields", beet.fixedSizeTuple([expiredOrderEventBeet])]],
      'PhoenixMarketEventRecord["ExpiredOrder"]'
    ),
  ],
]) as beet.FixableBeet<PhoenixMarketEvent, PhoenixMarketEvent>;
