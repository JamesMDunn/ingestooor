import type { ClobFillColumns, ITransactionMessage, ITransactionParser, QueryRowFromColumns } from "@lib/ingestor-sdk";
import { BaseClobFillParser } from "@lib/ingestor-sdk";

export class PhoenixFillParser extends BaseClobFillParser implements ITransactionParser<ClobFillColumns> {
  constructor() {
    super("Phoenix", "Fill", [{ program: "PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY" }]);
  }

  processTransaction(tx: ITransactionMessage): Promise<QueryRowFromColumns<ClobFillColumns>[]> {
    const ret: QueryRowFromColumns<ClobFillColumns> = ["a", "b", "c", "d", "e", 0, 1, 2, 3];
    return Promise.resolve([ret]);
  }
}
