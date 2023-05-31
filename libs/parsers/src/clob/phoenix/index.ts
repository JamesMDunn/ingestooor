import { PartiallyDecodedInstruction } from "@solana/web3.js";

import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchema, ClobFillSchemaRows } from "@lib/ingestor-sdk";
import { PROGRAM_ID, getPhoenixEventsFromTransactionData } from "./events";

export class PhoenixFillParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("Phoenix", [{ program: PROGRAM_ID }]);
  }

  fillSchema = new ClobFillSchema();

  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {

    const allData: SchemaRows<Column[]>[] = [];
    const data: ClobFillRow[] = [];

    const events = getPhoenixEventsFromTransactionData(tx.transaction);

    // const events = getPhoenixEventsFromTransactionData(tx.transaction);
    // for (const header of events.instructions) {
    //   const fills = header.events.filter(isPhoenixMarketEventFill);
    //   for (const fill of fills) {
    //     this.logger.verbose(`Phoenix Fill: ${JSON.stringify(fill)}`);

    //     //todo get market info from cache for lot and tick sizes
    //     const marketKey = header.header.market.toString();
    //     const accts = await tx.getAccountsDataAfter();
    //     const marketAcct = accts.find(a => a.key == marketKey);
    //     if (!marketAcct) {
    //       throw new Error(`Market account not found: ${marketKey}`);
    //     }
    //     const market = deserializeMarketData(Buffer.from(marketAcct.data, "base64"));
    //     const baseDecimals = market.header.baseParams.decimals;
    //     const quoteDecimals = market.header.quoteParams.decimals;

    //     data.push([
    //       1,
    //       1,
    //       marketKey,
    //       header.header.signer.toString(),
    //       fill.fields[0].makerId.toString(),
    //       //todo fix to be in units
    //       fill.fields[0].priceInTicks as number,
    //       toBN(market.header.baseLotSize)
    //         .mul(toBN(fill.fields[0].baseLotsFilled as number))
    //         .toNumber() / baseDecimals,
    //       0,
    //       0,
    //       undefined,
    //       0,
    //     ]);
    //   }
    // }

    //test
    const ret = new ClobFillSchemaRows([[1, 1, "market", "taker", "maker", 1, 2, 3, 4, undefined, 5]]);

    // const ret = new ClobFillSchemaRows(data);

    allData.push(ret as unknown as SchemaRows<Column[]>);

    return allData;
  }
}