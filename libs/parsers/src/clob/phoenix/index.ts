import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchema, ClobFillSchemaRows } from "@lib/ingestor-sdk";

import type { MarketData } from "./layouts";
import { FillEvent } from "./layouts";
import { deserializeMarketData, getPhoenixEventsFromTransactionData, PROGRAM_ID } from "./serialization";

export class PhoenixParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("Phoenix", [{ program: PROGRAM_ID }]);
  }

  fillSchema = new ClobFillSchema();

  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const allData: SchemaRows<Column[]>[] = [];
    const data: ClobFillRow[] = [];

    const events = getPhoenixEventsFromTransactionData(tx.transaction);
    for (const group of events) {
      const fills = group.events.filter((a) => a instanceof FillEvent) as FillEvent[];
      for (const fill of fills) {
        this.logger.verbose(`Phoenix Fill: ${JSON.stringify(fill)}`);

        const marketKey = group.header.market.toString();
        const market = await this.cache?.getOrSetObject<MarketData>(`phoenix-market-account-${marketKey}`, async () => {
          const accts = await tx.getAccountsDataAfter();
          const marketAcct = accts.find((a) => a.key === marketKey);
          if (!marketAcct?.account) {
            throw new Error(`Market account not found: ${marketKey}`);
          }
          return deserializeMarketData(marketAcct.account.data);
        });
        if (!market) {
          throw new Error(`Market account not found: ${marketKey}`);
        }
        // const baseDecimals = market.header.baseParams.decimals;
        // const quoteDecimals = market.header.quoteParams.decimals;

        data.push([
          1,
          marketKey,
          //missing multiplier here for ticks and lots, but hard to do without debug
          market.header.baseParams.mintKey.toString(),
          market.header.quoteParams.mintKey.toString(),
          group.header.signer.toString(),
          fill.makerId.toString(),
          //todo fix to be in units
          Number(fill.priceInTicks),
          Number(market.header.baseLotSize),
          //todo get fees
          0,
          0,
          undefined,
          0,
        ]);
      }
    }

    //test
    const ret = new ClobFillSchemaRows([
      [1, "market", "base mint", "quote mint", "taker", "maker", 1, 2, 3, 4, undefined, 0],
    ]);

    // const ret = new ClobFillSchemaRows(data);

    allData.push(ret as SchemaRows<Column[]>);

    return allData;
  }
}
