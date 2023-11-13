import type { ParsedTransactionWithMetaPubkeyString } from "@lib/ingestor-sdk";
import type { StringifyPubkeys } from "@lib/ingestor-sdk/utils/types";
import type * as web3 from "@solana/web3.js";
import * as bs58 from "bs58";

import type { MarketData, PhoenixEventsFromInstruction } from "./layouts";
import { marketDataLayout, phoenixEventsFromInstructionLayout } from "./layouts";

export const PROGRAM_ID = "PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY";

export function* getPhoenixEventsFromTransactionData(
  txData: ParsedTransactionWithMetaPubkeyString,
): Iterable<PhoenixEventsFromInstruction> {
  const meta = txData?.meta;
  if (meta === undefined) {
    return [];
  }

  if (meta?.err !== null) {
    return [];
  }

  const innerIxs = txData?.meta?.innerInstructions;
  if (!innerIxs || !txData || !txData.slot) {
    return [];
  }

  for (const ix of innerIxs) {
    for (const inner of ix.instructions) {
      const innerPDI = inner as StringifyPubkeys<web3.PartiallyDecodedInstruction>;
      if (!innerPDI?.data) {
        continue;
      }
      if (innerPDI.programId !== PROGRAM_ID) {
        continue;
      }
      const rawData = bs58.decode(innerPDI.data);
      if (rawData[0] === 15) {
        //log
        if (rawData[1] !== 1) {
          //audit header
          throw new Error("Unexpected leading audit header discriminator");
        }
        const data = rawData.slice(2); //cut off discriminator and initial audit log discriminator
        yield phoenixEventsFromInstructionLayout.decode(data);
      }
    }
  }
}

export function deserializeMarketData(data: Buffer): MarketData {
  const md = marketDataLayout.decode(data);
  return md;
}
