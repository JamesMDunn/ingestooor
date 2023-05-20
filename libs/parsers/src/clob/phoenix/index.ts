import { BaseClobFillParser, ClobFillColumns, ITransactionMessage, ITransactionParser, QueryRowFromColumns } from "@lib/ingestor-sdk";

export class PhoenixFillParser extends BaseClobFillParser implements ITransactionParser<ClobFillColumns> {
  constructor() {
    super("Phoenix", "Fill", [{ program: "PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY" }]);
  }

  async processTransaction(tx: ITransactionMessage): Promise<QueryRowFromColumns<ClobFillColumns>[]> {
    return [
      ["a","b","c","d","e",0,1,2,3],
    ];
  }
}