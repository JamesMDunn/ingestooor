import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, DLQException, getTokenAccountDataByKey } from "@lib/ingestor-sdk";
import { MintLayout, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";

import { type TokenMissingOwnerRow, TokenMissingOwnerSchemaRows } from "./schema.missing-owner";
import type { TokenSupplyRow } from "./schema.supply";
import { TokenSupplySchemaRows } from "./schema.supply";
import { type TokenTransferRow, TokenTransferSchemaRows } from "./schema.transfer";
import type {
  TokenProgramBurnCheckedEvent,
  TokenProgramBurnEvent,
  TokenProgramMintToCheckedEvent,
  TokenProgramMintToEvent,
  TokenProgramTransferCheckedEvent,
  TokenProgramTransferEvent,
} from "./utils";
import {
  eventIsBurn,
  eventIsBurnChecked,
  eventIsMintTo,
  eventIsMintToChecked,
  getSplVersionFromProgram,
  getTokenDataFromEvent,
  getTokenProgramEvents,
  tokenEventIsInnerIx,
} from "./utils";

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

    //keep track of token destination owner pubkeys which aren't in the tx
    const missingOwnerSet = new Set<string>();
    // put these in a set for fast lookup
    const accounts = new Set<string>(transaction.transaction.transaction.message.accountKeys.map((k) => k.pubkey));

    // Transfer events
    const tokenTransfers: TokenTransferRow[] = [];
    const { innerIxs: innerTransferIxs, outerIxs: outerTransferIxs } = getTokenProgramEvents<
      TokenProgramTransferEvent | TokenProgramTransferCheckedEvent
    >(transaction.transaction, ["transfer", "transferChecked"]);
    const allTransferEvents = outerTransferIxs.concat(innerTransferIxs);
    for (const event of allTransferEvents) {
      const parentProgramId = tokenEventIsInnerIx(event) ? event.parentProgramId : undefined;
      const { sourceAuthority, destinationAuthority, mint, amount, programId } = getTokenDataFromEvent(
        event,
        transaction,
      );
      const splVersion = getSplVersionFromProgram(programId);

      const sourceBalance = this.getPostTokenBalance(transaction, event.source);
      const destinationBalance = this.getPostTokenBalance(transaction, event.destination);

      tokenTransfers.push([
        sourceAuthority,
        destinationAuthority,
        mint,
        amount,
        sourceBalance,
        destinationBalance,
        parentProgramId,
        splVersion,
        transaction.transaction.transaction.signatures[0],
      ]);

      //check if owner is missing from tx's accounts
      if (!accounts.has(destinationAuthority)) {
        missingOwnerSet.add(destinationAuthority);
      }
    }

    // Supply changing events
    const supplyRows: TokenSupplyRow[] = [];
    const { innerIxs: innerSupplyEvents, outerIxs: outerSupplyEvents } = getTokenProgramEvents<
      TokenProgramMintToEvent | TokenProgramBurnEvent | TokenProgramMintToCheckedEvent | TokenProgramBurnCheckedEvent
    >(transaction.transaction, ["burn", "mintTo", "burnChecked", "mintToChecked"]);
    const allEvents = outerSupplyEvents.concat(innerSupplyEvents);
    for (const event of allEvents) {
      // get amount from the instruction
      const { mint } = event;
      const tokenAccountData = getTokenAccountDataByKey(event.account, transaction);
      const splVersion = tokenAccountData ? getSplVersionFromProgram(tokenAccountData.programId) : 1;
      const dataAfter = await transaction.getAccountDataAfter(mint);
      if (!dataAfter) {
        supplyRows.push([mint, 0, undefined, splVersion]);
        continue;
      }
      const mintAccountDecoded = MintLayout.decode(dataAfter);
      const { supply } = mintAccountDecoded;
      supplyRows.push([mint, supply.toString(), undefined, splVersion]);

      // Add extra transfer events to and from `null`
      let source: string | undefined;
      let destination: string | undefined;
      let sourceATA: string | undefined;
      let destinationATA: string | undefined;
      let parentProgramId: string | undefined;
      let amount: string;

      if (eventIsBurn(event) || eventIsBurnChecked(event)) {
        source = event.authority;
        sourceATA = event.account;
      } else if (eventIsMintTo(event) || eventIsMintToChecked(event)) {
        destinationATA = event.account;
        const tokenAccountData = getTokenAccountDataByKey(destinationATA, transaction);
        if (!tokenAccountData) {
          this.logger.warn(`Cannot find token account data for: ${destinationATA}`);
          continue;
        }
        destination = tokenAccountData.owner;
      }

      if (eventIsBurnChecked(event) || eventIsMintToChecked(event)) {
        amount = event.tokenAmount.amount;
      } else {
        amount = event.amount;
      }

      if (tokenEventIsInnerIx(event)) {
        parentProgramId = event.parentProgramId;
      }

      const sourceBalance = this.getPostTokenBalance(transaction, sourceATA);
      const destinationBalance = this.getPostTokenBalance(transaction, destinationATA);
      tokenTransfers.push([
        source,
        destination,
        mint,
        amount,
        sourceBalance,
        destinationBalance,
        parentProgramId,
        splVersion,
        transaction.transaction.transaction.signatures[0],
      ]);
    }

    const transferSchemaRows = new TokenTransferSchemaRows(tokenTransfers);
    allData.push(transferSchemaRows as SchemaRows<Column[]>);

    const supplySchemaRows = new TokenSupplySchemaRows(supplyRows);
    allData.push(supplySchemaRows as SchemaRows<Column[]>);

    // missing owner events
    if (missingOwnerSet.size > 0) {
      const missingOwnerRows: TokenMissingOwnerRow[] = Array.from(missingOwnerSet.values()).map(
        (a) => [a, transaction.transaction.transaction.signatures[0] ?? "unknown"] as TokenMissingOwnerRow,
      );
      const missingOwnerSchemaRows = new TokenMissingOwnerSchemaRows(missingOwnerRows);
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      allData.push(missingOwnerSchemaRows as any as SchemaRows<Column[]>);
    }

    return allData;
  }

  getPostTokenBalance(tx: ITransactionMessage, tokenAccount?: string) {
    if (!tokenAccount) {
      return undefined;
    }
    const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey === tokenAccount);
    if (acctIdx === -1) {
      throw new DLQException("Cannot find token account in tx");
    }

    return tx.transaction.meta.postTokenBalances?.[acctIdx]?.uiTokenAmount.amount ?? "0";
  }
}
