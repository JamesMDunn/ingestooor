import { BaseClobFillParser, ClobFillColumns, Parser, ITransactionParser, QueryRowFromColumns } from "@lib/ingestor-sdk";
import { ParsedTransaction, PublicKey } from "@solana/web3.js";

@Parser("Phoenix-engine", "Fill")
export class PhoenixFillParser extends BaseClobFillParser implements ITransactionParser<ClobFillColumns> {
  constructor() {
    super("Fill", [{ program: new PublicKey("PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY") }]);
  }

  async processTransaction(transaction: ParsedTransaction): Promise<QueryRowFromColumns<ClobFillColumns>[]> {
    return [
      ["a","b","c","d","e",0,1,2,3],
    ];
  }
}