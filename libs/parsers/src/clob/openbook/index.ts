import { BorshCoder, EventParser } from "@coral-xyz/anchor";
import { PublicKey } from "@solana/web3.js";

import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchemaRows, DLQException, stringify } from "@lib/ingestor-sdk";

import * as idl from "./idl.json";

//database lookup table id for this program
export const SERUM_IDS = new Map<string, number>([
    //openbook
    ["srmqPvymJeFKQ4zGQed1GFppgkRHL9kaELCbyksJtPX", 2],
    //serum v3
    ["9xQeWvG816bUx9EPjHmaT23yvVM2ZWbrrpZb9PusVFin", 5],
]);
const coder = new BorshCoder(idl.IDL);
//create an array of parsers for each program, and keep their pid with it for later
const parsers = Array.from(SERUM_IDS.entries())
  .map(a => ({ programId: a[1], parser: new EventParser(new PublicKey(a[0]), coder) }));

export class SerumParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("Serum", Array.from(SERUM_IDS.keys()).map(a => ({ program: a })));
  }

  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const allData: SchemaRows<Column[]>[] = [];
    const data: ClobFillRow[] = [];

    let logs = tx.transaction.meta?.logMessages;
    if (!logs) {
      throw new DLQException(`No logs found`);
    }

    const events = deserializeFillEvents(logs);

    //we assume that the fills come in pairs as the orders match
    let fill1;
    while (fill1 = events.next().value) {
      if (fill1) {
        const fill2 = events.next().value;
        if (!fill2) {
          throw new DLQException(`Only one fill event found`);
        }

        //assert fields match
        if (fill1.programId !== fill2.programId) {
          throw new DLQException(`Both fill events are not same program`);
        }
        if (fill1.event.data.market?.toString() !== fill2.event.data.market?.toString()) {
          throw new DLQException(`Both fill events are not same market`);
        }
        if (fill1.event.data.bid == fill2.event.data.bid) {
          throw new DLQException(`Both fill events are same bid type`);
        }
        if (fill1.event.data.maker == fill2.event.data.maker) {
          throw new DLQException(`Both fill events are same maker`);
        }

        const fills = [fill1, fill2];
        fills.sort((a, b) => a.event.data.bid ? -1 : 1);
        const [ buy, sell ] = fills;

        //assert amounts match (fees are in quote - base amount will match)
        if (buy?.event.data.nativeQtyReceived?.toString() != sell?.event.data.nativeQtyPaid?.toString()) {
          throw new DLQException(`buyer received does not match seller paid`);
        }

        this.logger.verbose(`Serum Fill program ${buy?.programId}: ${stringify(buy)}`);
        this.logger.debug(`Serum Fill nativeQtyPaid: ${buy?.event.data.nativeQtyPaid}`);
        this.logger.debug(`Serum Fill nativeQtyReceived: ${buy?.event.data.nativeQtyReceived}`);
        this.logger.debug(`Serum Fill nativeFeeOrRebate: ${buy?.event.data.nativeFeeOrRebate}`);
        this.logger.debug(`Serum Fill referrerRebate: ${buy?.event.data.referrerRebate}`);
        this.logger.debug(`Serum Fill orderId: ${buy?.event.data.orderId}`);
        this.logger.debug(`Serum Fill clientOrderId: ${buy?.event.data.clientOrderId}`);

        this.logger.verbose(`Serum Fill program ${sell?.programId}: ${stringify(sell)}`);
        this.logger.debug(`Serum Fill nativeQtyPaid: ${sell?.event.data.nativeQtyPaid}`);
        this.logger.debug(`Serum Fill nativeQtyReceived: ${sell?.event.data.nativeQtyReceived}`);
        this.logger.debug(`Serum Fill nativeFeeOrRebate: ${sell?.event.data.nativeFeeOrRebate}`);
        this.logger.debug(`Serum Fill referrerRebate: ${sell?.event.data.referrerRebate}`);
        this.logger.debug(`Serum Fill orderId: ${sell?.event.data.orderId}`);
        this.logger.debug(`Serum Fill clientOrderId: ${sell?.event.data.clientOrderId}`);
        
        // const ret = new ClobFillSchemaRows(data);

        // allData.push(ret as SchemaRows<Column[]>);
      }
    }

    return allData;
  }
}

export function *deserializeFillEvents(logs: string[]) {
  for (const { programId, parser } of parsers) {
    const events = parser.parseLogs(logs);
    for (const event of events) {
      yield { programId, event };
    }
  }
}