import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";
import { SystemProgram } from "@solana/web3.js";

import type { SOLTransferRow } from "./schema";
import { SOLTransferSchemaRows } from "./schema";
import type { SystemProgramTransferEvent } from "./utils";
import { getSystemProgramEvents } from "./utils";

export class SystemProgramParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("System Program", [{ program: SystemProgram.programId.toBase58() }]);
  }

  processTransaction(transaction: ITransactionMessage): SchemaRows<Column[]>[] {
    const allData: SchemaRows<Column[]>[] = [];
    const solTransfers: SOLTransferRow[] = [];
    const { innerIxs, outerIxs } = getSystemProgramEvents<SystemProgramTransferEvent>(transaction.transaction, [
      "transfer",
    ]);

    for (const event of outerIxs) {
      solTransfers.push([event.source, event.destination, event.lamports, undefined]);
    }
    if (outerIxs.length > 0) {
      this.logger.error(`Got ${outerIxs.length} outers!`);
    }

    for (const event of innerIxs) {
      solTransfers.push([event.source, event.destination, event.lamports, event.parentProgramId]);
    }

    const ret = new SOLTransferSchemaRows(solTransfers);
    allData.push(ret as unknown as SchemaRows<Column[]>);

    return allData;
  }
}
