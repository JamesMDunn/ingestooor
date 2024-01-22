import type { ITransactionMessage, type Transaction, type WithParentProgramId } from "@lib/ingestor-sdk";
import { getParentProgramIdOfInnerIx, getTokenAccountDataByKey, ixIsParsedIx } from "@lib/ingestor-sdk";
import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type { TokenAmount } from "@solana/web3.js";

// TODO: Add initializeMint?
export type TokenProgramIxType = "transfer" | "transferChecked" | "mintTo" | "mintToChecked" | "burn" | "burnChecked";
export interface TokenProgramEvent {
  type: TokenProgramIxType;
}

export enum SplVersion {
  V1 = 1,
  V2 = 2,
}

export interface TokenProgramTransferEvent extends TokenProgramEvent {
  type: "transfer";
  source: string;
  destination: string;
  authority: string;
  amount: string;
}

export interface TokenProgramTransferCheckedEvent extends TokenProgramEvent {
  type: "transferChecked";
  source: string;
  destination: string;
  authority: string;
  mint: string;
  tokenAmount: TokenAmount;
}

export interface TokenProgramMintToEvent extends TokenProgramEvent {
  type: "mintTo";
  account: string;
  amount: string;
  mint: string;
  mintAuthority: string;
}

export interface TokenProgramMintToCheckedEvent extends TokenProgramEvent {
  type: "mintToChecked";
  account: string;
  mint: string;
  mintAuthority: string;
  tokenAmount: TokenAmount;
}

export interface TokenProgramBurnEvent extends TokenProgramEvent {
  type: "burn";
  account: string;
  amount: string;
  authority: string;
  mint: string;
}

export interface TokenProgramBurnCheckedEvent extends TokenProgramEvent {
  type: "burnChecked";
  mint: string;
  account: string;
  authority: string;
  tokenAmount: TokenAmount;
}

export type TokenProgramEventMap<Event extends TokenProgramEvent = TokenProgramEvent> = {
  outerIxs: Event[];
  innerIxs: WithParentProgramId<Event>[];
};

const TOKEN_PROGRAM_ID_AS_STRING = TOKEN_PROGRAM_ID.toBase58();
const TOKEN_2022_PROGRAM_ID_AS_STRING = TOKEN_2022_PROGRAM_ID.toBase58();

export function getTokenProgramEvents<Event extends TokenProgramEvent = TokenProgramEvent>(
  tx: Transaction,
  ixFilter?: TokenProgramIxType[],
): TokenProgramEventMap<Event> {
  const result: TokenProgramEventMap<Event> = {
    outerIxs: [],
    innerIxs: [],
  };

  for (const outerIx of tx.transaction.message.instructions) {
    if (
      (outerIx.programId !== TOKEN_PROGRAM_ID_AS_STRING && outerIx.programId !== TOKEN_2022_PROGRAM_ID_AS_STRING) ||
      !ixIsParsedIx(outerIx)
    ) {
      continue;
    }
    if (ixFilter && !ixFilter.includes(outerIx.parsed.type)) {
      continue;
    }

    result.outerIxs.push({
      type: outerIx.parsed.type,
      ...outerIx.parsed.info,
    });
  }

  if (tx.meta.innerInstructions) {
    for (const innerIx of tx.meta.innerInstructions) {
      for (const ix of innerIx.instructions) {
        if (
          (ix.programId !== TOKEN_PROGRAM_ID_AS_STRING && ix.programId !== TOKEN_2022_PROGRAM_ID_AS_STRING) ||
          !ixIsParsedIx(ix)
        ) {
          continue;
        }
        if (ixFilter && !ixFilter.includes(ix.parsed.type)) {
          continue;
        }

        result.innerIxs.push({
          type: ix.parsed.type,
          ...ix.parsed.info,
          parentProgramId: getParentProgramIdOfInnerIx(tx, innerIx),
        });
      }
    }
  }

  return result;
}

export function getTokenDataFromEvent(
  event: TokenProgramTransferEvent | TokenProgramTransferCheckedEvent,
  transaction: ITransactionMessage,
) {
  const sourceAccountData = getTokenAccountDataByKey(event.source, transaction);
  const destinationAccountData = getTokenAccountDataByKey(event.destination, transaction);
  if (!sourceAccountData || !destinationAccountData) {
    throw new Error(`Cannot find token account data for: ${event.source} or ${event.destination}`);
  }
  if (!destinationAccountData.owner || !sourceAccountData.owner) {
    throw new Error(`Cannot find token account owner for: ${event.destination} or ${event.source}`);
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

  return {
    sourceAuthority,
    destinationAuthority,
    mint,
    amount,
    programId: sourceAccountData.programId,
  };
}

export function getSplVersionFromProgram(programId: string): number {
  switch (programId) {
    case TOKEN_PROGRAM_ID_AS_STRING:
      return SplVersion.V1;
    case TOKEN_2022_PROGRAM_ID_AS_STRING:
      return SplVersion.V2;
    default:
      return SplVersion.V1; //fallback to v1 if we don't know the program
  }
}

export function tokenEventIsInnerIx<T extends TokenProgramEvent = TokenProgramEvent>(
  event: T,
): event is WithParentProgramId<T> {
  return "parentProgramId" in event;
}

export function eventIsTransferChecked(event: TokenProgramEvent): event is TokenProgramTransferCheckedEvent {
  return event.type === "transferChecked";
}

export function eventIsTransfer(event: TokenProgramEvent): event is TokenProgramTransferEvent {
  return event.type === "transfer";
}

export function eventIsMintToChecked(event: TokenProgramEvent): event is TokenProgramMintToCheckedEvent {
  return event.type === "mintToChecked";
}

export function eventIsMintTo(event: TokenProgramEvent): event is TokenProgramMintToEvent {
  return event.type === "mintTo";
}

export function eventIsBurnChecked(event: TokenProgramEvent): event is TokenProgramBurnCheckedEvent {
  return event.type === "burnChecked";
}

export function eventIsBurn(event: TokenProgramEvent): event is TokenProgramBurnEvent {
  return event.type === "burn";
}
