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
      let mint = this.getMintForTokenAccountByKey(event.source, transaction);
      if (!mint) {
        // Try to get mint from destination address... *someone* has to have received/sent the tokens
        mint = this.getMintForTokenAccountByKey(event.destination, transaction);
      }
      if (!mint) {
        this.logger.error(`Cannot find mint for token account: ${event.source}`);
        continue;
      }

      tokenTransfers.push([event.source, event.destination, mint.toString(), event.amount, undefined]);
    }

    for (const event of innerIxs) {
      let mint = this.getMintForTokenAccountByKey(event.source, transaction);
      if (!mint) {
        // Try to get mint from destination address
        mint = this.getMintForTokenAccountByKey(event.destination, transaction);
      }
      if (!mint) {
        this.logger.error(`Cannot find mint for token account: ${event.source}`);
        continue;
      }

      tokenTransfers.push([event.source, event.destination, mint.toString(), event.amount, event.parentProgramId]);
    }

    const transferSchemaRows = new TokenTransferSchemaRows(tokenTransfers);
    allData.push(transferSchemaRows as SchemaRows<Column[]>);

    return allData;
  }

  getMintForTokenAccountByKey(key: string, tx: ITransactionMessage): string | undefined {
    // Get index of the token account
    const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey.toString() === key);
    if (acctIdx === -1) {
      return undefined;
    }

    const preAndPostBalances = [
      ...(tx.transaction.meta.preTokenBalances ?? []),
      ...(tx.transaction.meta.postTokenBalances ?? []),
    ];

    const { mint } = preAndPostBalances.find((b) => b.accountIndex === acctIdx) ?? {};
    return mint;
  }
}
