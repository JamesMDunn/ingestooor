import {
  getParentProgramIdOfInnerIx,
  ixIsParsedIx,
  type Transaction,
  type WithParentProgramId,
} from "@lib/ingestor-sdk";
import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";

// TODO: Add initializeMint, maybe mintTo?
export type TokenProgramIxType = "transfer";

export interface TokenProgramEvent {
  type: TokenProgramIxType;
}

export interface TokenProgramTransferEvent extends TokenProgramEvent {
  type: "transfer";
  source: string;
  destination: string;
  authority: string;
  amount: number;
}

export type TokenProgramEventMap<Event extends TokenProgramEvent = TokenProgramEvent> = {
  outerIxs: Event[];
  innerIxs: WithParentProgramId<Event>[];
};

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
      (outerIx.programId.toString() !== TOKEN_PROGRAM_ID.toString() &&
        outerIx.programId.toString() !== TOKEN_2022_PROGRAM_ID.toString()) ||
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
          (ix.programId.toString() !== TOKEN_PROGRAM_ID.toString() &&
            ix.programId.toString() !== TOKEN_2022_PROGRAM_ID.toString()) ||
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
