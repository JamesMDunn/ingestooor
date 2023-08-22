import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";
import { AccountLayout as TokenAccountLayout, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";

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

  async processTransaction(transaction: ITransactionMessage): Promise<SchemaRows<Column[]>[]> {
    const allData: SchemaRows<Column[]>[] = [];
    const tokenTransfers: TokenTransferRow[] = [];
    const { innerIxs, outerIxs } = getTokenProgramEvents<TokenProgramTransferEvent>(transaction.transaction, [
      "transfer",
    ]);

    for (const event of outerIxs) {
      let tokenAccount = await this.getAccount(event.source, transaction);
      if (!tokenAccount) {
        tokenAccount = await this.getAccount(event.destination, transaction);
      }
      // Absolutely need the mint, so skip if not present
      if (!tokenAccount) {
        continue;
      }
      const parsedTokenAccount = TokenAccountLayout.decode(tokenAccount);

      tokenTransfers.push([
        event.source,
        event.destination,
        parsedTokenAccount.mint.toString(),
        event.amount,
        undefined,
      ]);
    }

    for (const event of innerIxs) {
      let tokenAccount = await this.getAccount(event.source, transaction);
      if (!tokenAccount) {
        tokenAccount = await this.getAccount(event.destination, transaction);
      }
      // Absolutely need the mint, so skip if not present
      if (!tokenAccount) {
        continue;
      }
      const parsedTokenAccount = TokenAccountLayout.decode(tokenAccount);

      tokenTransfers.push([
        event.source,
        event.destination,
        parsedTokenAccount.mint.toString(),
        event.amount,
        event.parentProgramId,
      ]);
    }

    const transferSchemaRows = new TokenTransferSchemaRows(tokenTransfers);
    allData.push(transferSchemaRows as SchemaRows<Column[]>);

    return allData;
  }

  /**
   * Use for if you need an immutable value from the account, and don't care about the state before or after
   *
   * i.e. need the `mint` field from a token account
   */
  async getAccount(key: string, tx: ITransactionMessage): Promise<Buffer | null | undefined> {
    let mintAccount = await tx.getAccountDataBefore(key);
    if (!mintAccount) {
      mintAccount = await tx.getAccountDataAfter(key);
    }
    return mintAccount;
  }
}
