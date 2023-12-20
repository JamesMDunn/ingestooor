import type { Column, ITransactionMessage, ITransactionParser, SchemaRows } from "@lib/ingestor-sdk";
import { BaseParser, getTokenAccountDataByKey } from "@lib/ingestor-sdk";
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

    //keep track of token destination owner pubkeys which aren't in the tx
    const missingOwnerSet = new Set<string>();
    // put these in a set for fast lookup
    const accounts = new Set<string>(transaction.transaction.transaction.message.accountKeys.map((k) => k.pubkey));

    // Transfer events
    const tokenTransfers: TokenTransferRow[] = [];
    const { innerIxs: innerTransferIxs, outerIxs: outerTransferIxs } = getTokenProgramEvents<
      TokenProgramTransferEvent | TokenProgramTransferCheckedEvent
    >(transaction.transaction, ["transfer", "transferChecked"]);
    for (const event of outerTransferIxs) {
      const sourceAccountData = getTokenAccountDataByKey(event.source, transaction);
      const destinationAccountData = getTokenAccountDataByKey(event.destination, transaction);
      if (!sourceAccountData || !destinationAccountData) {
        this.logger.warn(`Cannot find token account data for: ${event.source} or ${event.destination}`);
        continue;
      }
      if (!destinationAccountData.owner || !sourceAccountData.owner) {
        this.logger.warn(`Cannot find token account owner for: ${event.destination} or ${event.source}`);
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

      //check if owner is missing from tx's accounts
      if (!accounts.has(destinationAuthority)) {
        missingOwnerSet.add(destinationAuthority);
      }
    }

    for (const event of innerTransferIxs) {
      const sourceAccountData = getTokenAccountDataByKey(event.source, transaction);
      const destinationAccountData = getTokenAccountDataByKey(event.destination, transaction);
      if (!sourceAccountData || !destinationAccountData) {
        this.logger.warn(`Cannot find token account data for: ${event.source} or ${event.destination}`);
        continue;
      }
      if (!destinationAccountData.owner || !sourceAccountData.owner) {
        this.logger.warn(`Cannot find token account owner for: ${event.destination} or ${event.source}`);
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
        const tokenAccountData = getTokenAccountDataByKey(event.account, transaction);
        if (!tokenAccountData) {
          this.logger.warn(`Cannot find token account data for: ${event.account}`);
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
}
