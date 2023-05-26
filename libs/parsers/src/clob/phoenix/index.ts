import type { ClobFillRow, Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, ClobFillSchema, ClobFillSchemaRows } from "@lib/ingestor-sdk";
import { PROGRAM_ID, getPhoenixEventsFromTransactionData } from "./events";
import { isPhoenixMarketEventFill } from "./types";

const logInstructionDiscriminator = 15;

export class PhoenixFillParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("Phoenix", [{ program: PROGRAM_ID }]);
  }

  fillSchema = new ClobFillSchema();

  processTransaction(tx: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {

    const allData: SchemaRows<Column[]>[] = [];
    const data: ClobFillRow[] = [];

    const events = getPhoenixEventsFromTransactionData(tx.transaction);
    for (const header of events.instructions) {
      const fills = header.events.filter(isPhoenixMarketEventFill);
      for (const fill of fills) {
        this.logger.verbose(`Phoenix Fill: ${JSON.stringify(fill)}`);
        data.push([
          header.header.market.toString(),
          header.header.signer.toString(),
          fill.fields[0].makerId.toString(),
          fill.fields[0].priceInTicks as number * fill.fields[0].baseLotsFilled as number,
          fill.fields[0].baseLotsFilled as number,
          0,
          0,
        ]);
      }
    }

    //test
    const ret = new ClobFillSchemaRows([["", "", "", 1, 2, 3, 4]]);

    // const ret = new ClobFillSchemaRows(data);

    allData.push(ret as unknown as SchemaRows<Column[]>);

    return Promise.resolve(allData);
  }
}