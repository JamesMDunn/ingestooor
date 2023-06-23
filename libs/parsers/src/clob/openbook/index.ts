import { BorshCoder, EventParser } from "@coral-xyz/anchor";
import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchemaRows, DLQException, sleep, stringify } from "@lib/ingestor-sdk";
import { PublicKey } from "@solana/web3.js";
import BigNumber from "bignumber.js";

import * as idl from "./idl.json";
import type { Market } from "./layouts";
import { marketLayout } from "./layouts";
import type { FillEvent } from "./types";
import { fromAnchorType, parseFillEvent } from "./types";

export const OPENBOOK_ID = "srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX";

const coder = new BorshCoder(idl.IDL);

const parser = new EventParser(new PublicKey(OPENBOOK_ID), coder);

/// Openbook publishes events during the "ConsumerEvents" ix which we can easily grab. However,
/// because it uses a seperate "settle" ix, we dont have mints in the tx - and the market account
/// doesn't store those. So we do have to lookup the mint decimals from the chain - but using the utils
/// function it caches and makes it easy.
/// Where things got tough here is that each side of a fill is published independently, so we have to
/// match them up. See `getBuySellPair` for that, but basically we have to fall back to caching
/// to span the tx boundry.
export class OpenbookParser extends BaseParser implements ITransactionParser {
  programId?: number;

  constructor() {
    super("Openbook", [{ program: OPENBOOK_ID }]);
  }

  async startup() {
    this.programId = await this.utility?.resolveProgramId(OPENBOOK_ID, "Openbook");
    this.logger.log(`Openbook programId: ${this.programId}`);
  }
  
  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const data: ClobFillRow[] = [];

    if (!tx.transaction.transaction.signatures[0]) {
      throw new DLQException(`No signature found`);
    }

    const logs = tx.transaction.meta?.logMessages;
    if (!logs) {
      throw new DLQException(`No logs found`);
    }

    const events: (FillEvent | null)[] = Array.from(deserializeFillEvents(logs));

    for (let i = 0; i < events.length; i++) {
      const fills = await this.getBuySellPair(events, i, tx.transaction.transaction.signatures[0]);
      if (!fills) {
        continue;
      }
      const [buy, sell] = fills;

      //assert amounts match (fees are in quote - base amount will match)
      if (buy?.nativeQtyReceived?.toString() !== sell?.nativeQtyPaid?.toString()) {
        throw new DLQException(`buyer received does not match seller paid`);
      }

      //get general info
      const taker = buy.maker ? sell?.openOrdersOwner : buy?.openOrdersOwner;
      const maker = buy.maker ? buy?.openOrdersOwner : sell?.openOrdersOwner;

      //get market info
      const marketKey = buy.market;
      const market = await this.cache?.getOrSetObject<Market>(
        `openbook:market:${marketKey}`,
        async (): Promise<Market> => {
          const accounts = await tx.getAccountsDataAfter();
          const marketAccount = accounts.find((a) => a.key === marketKey);
          if (!marketAccount?.account) {
            throw new Error(`Market account not found`);
          }
          return marketLayout.decode(marketAccount.account?.data);
        },
      );

      if (!market) {
        throw new Error(`Market not found`);
      }

      const baseMintString = market.baseMint.toString();
      const quoteMintString = market.quoteMint.toString();

      //get token decimals
      const [baseDec, quoteDec] = await Promise.all([
        this.utility?.getMintDecimals(baseMintString),
        this.utility?.getMintDecimals(quoteMintString),
      ]);
      if (!baseDec || !quoteDec) {
        throw new DLQException(`Mint decimals not found`);
      }

      //compute amounts into data
      const size = BigNumber(buy.nativeQtyReceived.toString())
        .div(10 ** baseDec)
        .toNumber();
      const nativePaidBeforeFees = buy.maker
        ? buy.nativeQtyPaid + buy.nativeFeeOrRebate
        : buy.nativeQtyPaid - buy.nativeFeeOrRebate;
      const price = BigNumber(nativePaidBeforeFees.toString())
        .div(10 ** quoteDec)
        .div(size)
        .toNumber();

      const takerFeeNative = buy.maker ? sell.nativeFeeOrRebate : buy.nativeFeeOrRebate;
      const takerFee = BigNumber(takerFeeNative.toString())
        .div(10 ** quoteDec)
        .toNumber();
      const makerFeeNative = -1n * (buy.maker ? buy.nativeFeeOrRebate : sell.nativeFeeOrRebate);
      const makerFee = BigNumber(makerFeeNative.toString())
        .div(10 ** quoteDec)
        .toNumber();
      const referrerFeeNative = (buy.maker ? sell.referrerRebate : buy.referrerRebate) ?? 0;
      const referrerFee = BigNumber(referrerFeeNative.toString())
        .div(10 ** quoteDec)
        .toNumber();

      this.logger.verbose(
        `Openbook Fill tx ${tx.transaction.transaction.signatures[0]}: ${
          sell.maker ? "BUY" : "SELL"
        } ${size} ${baseMintString} @ ${price} ${quoteMintString} buy fee: ${buy.nativeFeeOrRebate} ref ${
          buy.referrerRebate
        } sell fee: ${sell.nativeFeeOrRebate} ref ${sell.referrerRebate}`,
      );

      data.push([
        this.programId ?? -1,
        buy.market,
        baseMintString,
        quoteMintString,
        taker,
        maker,
        buy.maker,
        size,
        price,
        takerFee,
        makerFee,
        undefined,
        referrerFee,
      ]);
    }

    if (data.length > 0) {
      return [new ClobFillSchemaRows(data) as SchemaRows<Column[]>];
    } else {
      return [];
    }
  }

  //we try and match fills by looking for the other side of the fill in the same tx
  //when not found we check the cache for the other side of the fill
  //when not found we add our side to the cache and return null
  async getBuySellPair(events: (FillEvent | null)[], i: number, txSig: string): Promise<[FillEvent, FillEvent] | null> {
    const fill1 = events[i];
    if (!fill1) {
      return null;
    }
    let fill2: FillEvent | null | undefined = null; //represents the other side of the fill if we find it
    //find the other side of this order in the current fill events
    const otherSideIdx = events.findIndex((a) =>
      !!a && a?.bid !== fill1?.bid && a?.maker !== fill1?.maker && a?.market === fill1?.market && a?.bid
        ? a?.nativeQtyReceived?.toString() === fill1?.nativeQtyPaid?.toString()
        : a?.nativeQtyPaid?.toString() === fill1?.nativeQtyReceived?.toString(),
    );
    if (otherSideIdx >= 0) {
      this.logger.verbose(`fill matched`);
      //we found the other side of this fill
      fill2 = events[otherSideIdx];
      events[i] = null; //remove this fill from the list
      events[otherSideIdx] = null; //remove the other side from the list
    } else {
      if (fill1.bid) {
        //arbitrary which side and how long I chose for this, but one of the two sides of the trade should really wait for
        //a couple seconds to help avoid a race condition where the other side is another tx processing at the
        //same time or very shortly after.
        this.logger.verbose(`(bid side, sleeping for 10s first)`);
        await sleep(10000);
      }
      //we didn't find the other side of this fill, so we need to look in cache
      //look in cache for fill with key openbook:fill:<market>:<maker/taker>:<bid/ask>:<baseQty>
      const otherSideCacheKey = `openbook:fill:${fill1?.market}:${fill1?.maker ? "taker" : "maker"}:${
        fill1?.bid ? "ask" : "bid"
      }:${fill1?.bid ? fill1?.nativeQtyReceived?.toString() : fill1?.nativeQtyPaid?.toString()}`;
      this.logger.debug(`looking in cache for other side of fill; key ${otherSideCacheKey}`);
      const cacheVal = await this.cache?.get(otherSideCacheKey);
      if (cacheVal) {
        this.logger.debug(`found other side of a fill in cache`);
        //remove from cache
        await this.cache?.del(otherSideCacheKey);
        fill2 = parseFillEvent(cacheVal);
        events[i] = null; //remove this fill from the list
      } else {
        //we didn't find the other side of this fill in cache, so we need to store this fill in cache
        const cacheKey = `openbook:fill:${fill1?.market}:${fill1?.maker ? "maker" : "taker"}:${
          fill1?.bid ? "bid" : "ask"
        }:${fill1?.bid ? fill1?.nativeQtyReceived?.toString() : fill1?.nativeQtyPaid?.toString()}`;
        this.logger.debug(`other side of fill NOT found in cache. caching this side; key ${cacheKey} tx ${txSig}`);
        this.logger.verbose(`all events when no match for index ${i}: ${stringify(events)}`);
        //override ttl to a shorter time. default is loooong time
        await this.cache?.set(cacheKey, stringify(fill1), 600000);
        //go to next record
        return null;
      }
    }

    const fills = [fill1, fill2];
    fills.sort((a, _b) => (a?.bid ? -1 : 1));
    return fills as [FillEvent, FillEvent];
  }
}

export function* deserializeFillEvents(logs: string[]): Iterable<FillEvent> {
  const events = parser.parseLogs(logs);
  for (const event of events) {
    const fillEvent = fromAnchorType(event);
    yield fillEvent;
  }
}
