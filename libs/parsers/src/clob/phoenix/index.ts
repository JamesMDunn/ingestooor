import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchemaRows, DLQException, stringify } from "@lib/ingestor-sdk";
import BigNumber from "bignumber.js";

import type { MarketData } from "./layouts";
import { FillEvent, isBid } from "./layouts";
import { deserializeMarketData, getPhoenixEventsFromTransactionData, PROGRAM_ID } from "./serialization";

/// Phoenix dex publishes events via a dummy CPI instruction. We can easily grab fills from there
/// and they also include the market account in all txs, which has a lot of useful info including
/// the decimals we need and such.
export class PhoenixParser extends BaseParser implements ITransactionParser {
  programId?: number;

  constructor() {
    super("Phoenix", [{ program: PROGRAM_ID }]);
  }

  async startup() {
    this.programId = await this.utility?.resolveProgramId(PROGRAM_ID, "Phoenix");
    this.logger.log(`Phoenix programId: ${this.programId}`);
  }

  async processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const allData: SchemaRows<Column[]>[] = [];
    const data: ClobFillRow[] = [];

    const events = getPhoenixEventsFromTransactionData(tx.transaction);
    for (const group of events) {
      const fills = group.events.filter((a) => a instanceof FillEvent) as FillEvent[];
      for (const fill of fills) {
        this.logger.verbose(`Phoenix Fill: ${stringify(fill)}`);

        const marketKey = group.header.market.toString();
        const market = await this.cache?.getOrSetObject<MarketData>(`phoenix:market-account:${marketKey}`, async () => {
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
        this.logger.verbose(`Market: ${stringify(market)}`);

        const baseDecimalsDivisor = new BigNumber(10).pow(market.header.baseParams.decimals);

        const baseAtomsBN = new BigNumber(market.header.baseLotSize.toString()).times(
          new BigNumber(fill.baseLotsFilled.toString()),
        );
        const baseUnitsBN = baseAtomsBN.dividedBy(baseDecimalsDivisor);
        if (baseUnitsBN.gt(new BigNumber(Number.MAX_SAFE_INTEGER))) {
          throw new DLQException(`baseUnitsBN too large: ${baseUnitsBN.toString()}`);
        }
        const baseUnits = baseUnitsBN.toNumber();

        const quoteDecimalsDivisor = new BigNumber(10).pow(market.header.quoteParams.decimals);

        const priceAtomsBN = new BigNumber(market.header.tickSizeInQuoteAtomsPerBaseUnit.toString()).times(
          new BigNumber(fill.priceInTicks.toString()),
        );
        const priceUnitsBN = priceAtomsBN.dividedBy(quoteDecimalsDivisor);
        if (priceUnitsBN.gt(new BigNumber(Number.MAX_SAFE_INTEGER))) {
          throw new DLQException(`priceUnitsBN too large: ${priceUnitsBN.toString()}`);
        }
        const priceUnits = priceUnitsBN.toNumber();

        const feeUnitsBN = baseUnitsBN
          .times(priceUnitsBN)
          .times(new BigNumber(market.takerFeeBps.toString()))
          .dividedBy(new BigNumber(10000));
        if (feeUnitsBN.gt(new BigNumber(Number.MAX_SAFE_INTEGER))) {
          throw new DLQException(`feeUnitsBN too large: ${feeUnitsBN.toString()}`);
        }
        const feeUnits = feeUnitsBN.toNumber();
        const isBidSide = isBid(fill.orderSequenceNumber);

        data.push([
          this.programId ?? -1,
          marketKey,
          market.header.baseParams.mintKey.toString(),
          market.header.quoteParams.mintKey.toString(),
          group.header.signer.toString(),
          fill.makerId.toString(),
          isBidSide,
          baseUnits,
          priceUnits,
          feeUnits,
          0,
          undefined,
          0,
        ]);
      }
    }

    //test
    // const ret = new ClobFillSchemaRows([
    //   [1, "market", "base mint", "quote mint", "taker", "maker", 1, 2, 3, 4, undefined, 0],
    // ]);

    const ret = new ClobFillSchemaRows(data);

    allData.push(ret as SchemaRows<Column[]>);

    return allData;
  }
}
