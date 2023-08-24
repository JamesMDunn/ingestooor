import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";
import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";

import { type TokenTransferRow, TokenTransferSchemaRows } from "./schema";
import type { TokenProgramTransferEvent } from "./utils";
import { getTokenProgramEvents } from "./utils";

export class TokenProgramParser extends BaseParser implements ITransactionParser {
  constructor() {
    super("Token Program", [
      {
        program: TOKEN_PROGRAM_ID.toBase58(),
      },
      {
        program: TOKEN_2022_PROGRAM_ID.toBase58(),
      },
    ]);
  }

  processTransaction(transaction: ITransactionMessage): SchemaRows<Column[]>[] {
    const allData: SchemaRows<Column[]>[] = [];
    const tokenTransfers: TokenTransferRow[] = [];
    const { innerIxs, outerIxs } = getTokenProgramEvents<TokenProgramTransferEvent>(transaction.transaction, [
      "transfer",
    ]);

    for (const event of outerIxs) {
      const sourceAccountData = this.getTokenAccountDataByKey(event.source, transaction);
      const destinationAccountData = this.getTokenAccountDataByKey(event.destination, transaction);
      if (!sourceAccountData || !destinationAccountData) {
        this.logger.error(`Cannot find token account data for: ${event.source} or ${event.destination}`);
        continue;
      }
      if (!destinationAccountData.owner || !sourceAccountData.owner) {
        this.logger.error(`Cannot find token account owner for: ${event.destination} or ${event.source}`);
        continue;
      }
      const mint = sourceAccountData.mint ?? destinationAccountData.mint;
      const sourceAuthority = sourceAccountData.owner;
      const destinationAuthority = destinationAccountData.owner;

      tokenTransfers.push([sourceAuthority, destinationAuthority, mint, event.amount, undefined]);
    }

    for (const event of innerIxs) {
      const sourceAccountData = this.getTokenAccountDataByKey(event.source, transaction);
      const destinationAccountData = this.getTokenAccountDataByKey(event.destination, transaction);
      if (!sourceAccountData || !destinationAccountData) {
        this.logger.error(`Cannot find token account data for: ${event.source} or ${event.destination}`);
        continue;
      }
      if (!destinationAccountData.owner || !sourceAccountData.owner) {
        this.logger.error(`Cannot find token account owner for: ${event.destination} or ${event.source}`);
        continue;
      }
      const mint = sourceAccountData.mint ?? destinationAccountData.mint;
      const sourceAuthority = sourceAccountData.owner;
      const destinationAuthority = destinationAccountData.owner;

      tokenTransfers.push([sourceAuthority, destinationAuthority, mint, event.amount, event.parentProgramId]);
    }

    const transferSchemaRows = new TokenTransferSchemaRows(tokenTransfers);
    allData.push(transferSchemaRows as SchemaRows<Column[]>);

    return allData;
  }

  getTokenAccountDataByKey(key: string, tx: ITransactionMessage) {
    // Get index of the token account
    const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey.toString() === key);
    if (acctIdx === -1) {
      return undefined;
    }

    const preAndPostBalances = tx.transaction.meta.preTokenBalances?.concat(
      tx.transaction.meta.postTokenBalances ?? [],
    );

    const accData = preAndPostBalances?.find((b) => b.accountIndex === acctIdx);
    return accData;
  }
}
