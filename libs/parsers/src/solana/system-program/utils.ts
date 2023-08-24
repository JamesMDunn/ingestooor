import type { Transaction, WithParentProgramId } from "@lib/ingestor-sdk";
import { getParentProgramIdOfInnerIx, ixIsParsedIx } from "@lib/ingestor-sdk";
import { SystemProgram } from "@solana/web3.js";

export type SystemProgramTxType = "transfer" | "createAccount";

export interface SystemProgramEvent {
  type: SystemProgramTxType;
}

export interface SystemProgramTransferEvent extends SystemProgramEvent {
  type: "transfer";
  source: string;
  destination: string;
  lamports: number;
}

export interface SystemProgramCreateAccountEvent extends SystemProgramEvent {
  type: "createAccount";
  newAccount: string;
  lamports: number;
  space: number;
  owner: string;
}

export type SystemProgramEventMap<Event extends SystemProgramEvent = SystemProgramEvent> = {
  outerIxs: Event[];
  innerIxs: WithParentProgramId<Event>[];
};

/**
 * Returns inner and outer instuctions
 */
export function getSystemProgramEvents<Event extends SystemProgramEvent = SystemProgramEvent>(
  tx: Transaction,
  ixFilter?: SystemProgramTxType[],
): SystemProgramEventMap<Event> {
  const result: SystemProgramEventMap<Event> = {
    outerIxs: [],
    innerIxs: [],
  };
  // Outers
  for (const outerIx of tx.transaction.message.instructions) {
    // TODO: FIX TXN TYPES. `programId` is a STRING, not a PUBKEY! This goes for all `PublicKey`s in the ITransactionMessage
    if (outerIx.programId.toString() !== SystemProgram.programId.toString() || !ixIsParsedIx(outerIx)) {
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

  // Inners
  if (tx.meta.innerInstructions) {
    for (const innerIx of tx.meta.innerInstructions) {
      for (const ix of innerIx.instructions) {
        if (ix.programId.toString() !== SystemProgram.programId.toString() || !ixIsParsedIx(ix)) {
          continue;
        }
        if (ixFilter && !ixFilter.includes(ix.parsed.type)) {
          continue;
        }
        result.innerIxs.push({
          type: ix.parsed.type,
          parentProgramId: getParentProgramIdOfInnerIx(tx, innerIx),
          ...ix.parsed.info,
        });
      }
    }
  }
  return result;
}
