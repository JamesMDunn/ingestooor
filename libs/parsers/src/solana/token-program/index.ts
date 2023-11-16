import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser } from "@lib/ingestor-sdk";
import type { StringifyPubkeys } from "@lib/ingestor-sdk/utils/types";
import { MintLayout, TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type { TokenBalance } from "@solana/web3.js";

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
  eventIsTransfer,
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

    // Transfer events
    const tokenTransfers: TokenTransferRow[] = [];
    const { innerIxs: innerTransferIxs, outerIxs: outerTransferIxs } = getTokenProgramEvents<
      TokenProgramTransferEvent | TokenProgramTransferCheckedEvent
    >(transaction.transaction, ["transfer", "transferChecked"]);
    for (const event of outerTransferIxs) {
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
      let amount: number | string;
      if (eventIsTransfer(event)) {
        amount = event.amount;
      } else {
        // transferChecked
        amount = event.tokenAmount.amount;
      }

      tokenTransfers.push([sourceAuthority, destinationAuthority, mint, amount, undefined]);
    }

    for (const event of innerTransferIxs) {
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

      let amount: number | string;
      if (eventIsTransfer(event)) {
        amount = event.amount;
      } else {
        // transferChecked
        amount = event.tokenAmount.amount;
      }

      tokenTransfers.push([sourceAuthority, destinationAuthority, mint, amount, event.parentProgramId]);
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
      const dataAfter = await transaction.getAccountDataAfter(mint);
      if (!dataAfter) {
        supplyRows.push([mint, 0, undefined]);
        continue;
      }
      const mintAccountDecoded = MintLayout.decode(dataAfter);
      const { supply } = mintAccountDecoded;
      supplyRows.push([mint, supply.toString(), undefined]);

      // Add extra transfer events to and from `null`
      let source: string | undefined;
      let destination: string | undefined;
      let parentProgramId: string | undefined;
      let amount: string;
      if (eventIsBurn(event) || eventIsBurnChecked(event)) {
        source = event.authority;
      } else if (eventIsMintTo(event) || eventIsMintToChecked(event)) {
        const tokenAccountData = this.getTokenAccountDataByKey(event.account, transaction);
        if (!tokenAccountData) {
          this.logger.error(`Cannot find token account data for: ${event.account}`);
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
      tokenTransfers.push([source, destination, mint, amount, parentProgramId]);
    }

    const transferSchemaRows = new TokenTransferSchemaRows(tokenTransfers);
    allData.push(transferSchemaRows as SchemaRows<Column[]>);

    const supplySchemaRows = new TokenSupplySchemaRows(supplyRows);
    allData.push(supplySchemaRows as SchemaRows<Column[]>);

    return allData;
  }

  getTokenAccountDataByKey(key: string, tx: ITransactionMessage): StringifyPubkeys<TokenBalance> | undefined {
    // Get index of the token account
    const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey === key);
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
