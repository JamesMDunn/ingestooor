import * as web3 from "@solana/web3.js";
import { PhoenixEventsFromInstruction, phoenixEventsFromInstructionLayout } from "./layouts";
import * as bs58 from "bs58";

export const PROGRAM_ID = "PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY";

export type PhoenixTransaction = {
    instructions: Array<PhoenixEventsFromInstruction>;
    signature?: string;
    txReceived: boolean;
    txFailed: boolean;
  };

export function getPhoenixEventsFromTransactionData(
    txData: web3.ParsedTransactionWithMeta
  ): PhoenixTransaction {
    const meta = txData?.meta;
    if (meta === undefined) {
      return { instructions: [], txReceived: false, txFailed: true };
    }
  
    if (meta?.err !== null) {
      return { instructions: [], txReceived: true, txFailed: true };
    }
  
    const innerIxs = txData?.meta?.innerInstructions;
    if (!innerIxs || !txData || !txData.slot) {
      return { instructions: [], txReceived: true, txFailed: true };
    }
  
    const logData: Array<Uint8Array> = [];
    for (const ix of innerIxs) {
      for (const inner of ix.instructions) {
        if (inner.programId.toString() != PROGRAM_ID) {
          continue;
        }
        const rawData = bs58.decode(
          (inner as any).data
        );
        if (rawData[0] == 15) {
          if (rawData[1] != 1) {
            throw new Error("Unexpected leading audit header discriminator");
          }
          logData.push(rawData.slice(2)); //cut off discriminator and initial audit log discriminator
        }
      }
    }
    const instructions = new Array<PhoenixEventsFromInstruction>();
  
    for (const data of logData) {
      instructions.push(phoenixEventsFromInstructionLayout.decode(data));
    }
    return {
      instructions: instructions,
      signature: txData.transaction.signatures[0],
      txReceived: true,
      txFailed: false,
    };
  }
