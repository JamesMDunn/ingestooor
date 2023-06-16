import { BorshCoder, EventParser } from "@coral-xyz/anchor";
import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchemaRows, DLQException, sleep, stringify } from "@lib/ingestor-sdk";
import { PublicKey } from "@solana/web3.js";

import * as idl from "./idl.json";
import type { FillEventWrapper } from "./types";
import { fromAnchorType, parseFillEventWrapper } from "./types";

//database lookup table id for this program
export const SERUM_IDS = new Map<string, number>([
  //openbook
  ["srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX", 2],
  //serum v3
  ["9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin", 3],
]);
const coder = new BorshCoder(idl.IDL);
//create an array of parsers for each program, and keep their pid with it for later
const parsers = Array.from(SERUM_IDS.entries()).map((a) => ({
  programId: a[1],
  parser: new EventParser(new PublicKey(a[0]), coder),
}));

export class SerumParser extends BaseParser implements ITransactionParser {
  constructor() {
    super(
      "Serum",
      Array.from(SERUM_IDS.keys()).map((a) => ({ program: a })),
    );
  }

  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const data: ClobFillRow[] = [];

    const logs = tx.transaction.meta?.logMessages;
    if (!logs) {
      throw new DLQException(`No logs found`);
    }

    const events: (FillEventWrapper | null)[] = Array.from(deserializeFillEvents(logs));

    for (let i = 0; i < events.length; i++) {
      const fill1 = events[i];
      if (!fill1) {
        continue;
      }
      let fill2: FillEventWrapper | null | undefined = null; //represents the other side of the fill if we find it
      //find the other side of this order in the current fill events
      const otherSideIdx = events.findIndex((a) =>
        !!a &&
        a?.fillEvent.bid !== fill1?.fillEvent.bid &&
        a?.fillEvent.maker !== fill1?.fillEvent.maker &&
        a?.fillEvent.market === fill1?.fillEvent.market &&
        a?.fillEvent.bid
          ? a?.fillEvent.nativeQtyReceived?.toString() === fill1?.fillEvent.nativeQtyPaid?.toString()
          : a?.fillEvent.nativeQtyPaid?.toString() === fill1?.fillEvent.nativeQtyReceived?.toString(),
      );
      if (otherSideIdx >= 0) {
        this.logger.verbose(`fill matched`);
        //we found the other side of this fill
        fill2 = events[otherSideIdx];
        events[i] = null; //remove this fill from the list
        events[otherSideIdx] = null; //remove the other side from the list
      } else {
        if (fill1.fillEvent.bid) {
          //arbitrary which side and how long I chose for this, but one of the two sides of the trade should really wait for
          //a couple seconds to help avoid a race condition where the other side is another tx processing at the
          //same time or very shortly after.
          this.logger.verbose(`(bid side, sleeping for 10s first)`);
          await sleep(10000);
        }
        //we didn't find the other side of this fill, so we need to look in cache
        //look in cache for fill with key serum-fill:<market>:<maker/taker>:<bid/ask>:<baseQty>
        const otherSideCacheKey = `serum:fill:${fill1?.fillEvent.market}:${
          fill1?.fillEvent.maker ? "taker" : "maker"
        }:${fill1?.fillEvent.bid ? "ask" : "bid"}:${
          fill1?.fillEvent.bid
            ? fill1?.fillEvent.nativeQtyReceived?.toString()
            : fill1?.fillEvent.nativeQtyPaid?.toString()
        }`;
        this.logger.debug(`looking in cache for other side of fill; key ${otherSideCacheKey}`);
        const cacheVal = await this.cache?.get(otherSideCacheKey);
        if (cacheVal) {
          this.logger.debug(`found other side of a fill in cache`);
          //remove from cache
          await this.cache?.del(otherSideCacheKey);
          fill2 = parseFillEventWrapper(cacheVal);
          events[i] = null; //remove this fill from the list
        } else {
          //we didn't find the other side of this fill in cache, so we need to store this fill in cache
          const cacheKey = `serum:fill:${fill1?.fillEvent.market}:${fill1?.fillEvent.maker ? "maker" : "taker"}:${
            fill1?.fillEvent.bid ? "bid" : "ask"
          }:${
            fill1?.fillEvent.bid
              ? fill1?.fillEvent.nativeQtyReceived?.toString()
              : fill1?.fillEvent.nativeQtyPaid?.toString()
          }`;
          this.logger.debug(
            `other side of fill NOT found in cache. caching this side; key ${cacheKey} tx ${tx.transaction.transaction.signatures[0]}`,
          );
          this.logger.verbose(`all events when no match for index ${i}: ${stringify(events)}`);
          //override ttl to a shorter time. default is loooong time
          await this.cache?.set(cacheKey, stringify(fill1), 600000);
          //go to next record
          continue;
        }
      }

      const fills = [fill1, fill2];
      fills.sort((a, _b) => (a?.fillEvent.bid ? -1 : 1));
      const [buy, sell] = fills;

      //assert amounts match (fees are in quote - base amount will match)
      if (buy?.fillEvent.nativeQtyReceived?.toString() !== sell?.fillEvent.nativeQtyPaid?.toString()) {
        throw new DLQException(`buyer received does not match seller paid`);
      }

      this.logger.verbose(`Serum Fill program ${buy?.programId}: ${stringify(buy)}`);
      this.logger.debug(`Serum Fill nativeQtyPaid: ${buy?.fillEvent.nativeQtyPaid}`);
      this.logger.debug(`Serum Fill nativeQtyReceived: ${buy?.fillEvent.nativeQtyReceived}`);
      this.logger.debug(`Serum Fill nativeFeeOrRebate: ${buy?.fillEvent.nativeFeeOrRebate}`);
      this.logger.debug(`Serum Fill referrerRebate: ${buy?.fillEvent.referrerRebate}`);

      this.logger.verbose(`Serum Fill program ${sell?.programId}: ${stringify(sell)}`);
      this.logger.debug(`Serum Fill nativeQtyPaid: ${sell?.fillEvent.nativeQtyPaid}`);
      this.logger.debug(`Serum Fill nativeQtyReceived: ${sell?.fillEvent.nativeQtyReceived}`);
      this.logger.debug(`Serum Fill nativeFeeOrRebate: ${sell?.fillEvent.nativeFeeOrRebate}`);
      this.logger.debug(`Serum Fill referrerRebate: ${sell?.fillEvent.referrerRebate}`);

      //get general info
      const taker = fill1.fillEvent.maker ? fill2?.fillEvent.openOrdersOwner : fill1?.fillEvent.openOrdersOwner;
      const maker = fill1.fillEvent.maker ? fill1?.fillEvent.openOrdersOwner : fill2?.fillEvent.openOrdersOwner;

      //get market info

      //get token decimals

      //compute amounts into data
      // const baseQty = (fill1?.fillEvent.bid ? fill1?.fillEvent.nativeQtyReceived : fill1?.fillEvent.nativeQtyPaid);

      //test
      data.push([
        fill1.programId,
        fill1.fillEvent.market,
        "base mint",
        "quote mint",
        taker,
        maker,
        1,
        2,
        3,
        4,
        undefined,
        0,
      ]);
    }

    if (data.length > 0) {
      return [new ClobFillSchemaRows(data) as SchemaRows<Column[]>];
    } else {
      return [];
    }
  }
}

export function* deserializeFillEvents(logs: string[]): Iterable<FillEventWrapper> {
  for (const { programId, parser } of parsers) {
    const events = parser.parseLogs(logs);
    for (const event of events) {
      const fillEvent = fromAnchorType(event);
      yield { programId, fillEvent };
    }
  }
}
