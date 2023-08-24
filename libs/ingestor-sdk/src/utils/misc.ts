import type { ParsedInnerInstruction, ParsedInstruction, PartiallyDecodedInstruction } from "@solana/web3.js";

import type { Transaction } from "../types/solana_types";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function stringify(obj: any): string {
  return JSON.stringify(obj, (key, value) => (typeof value === "bigint" ? value.toString() : value), 2);
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function ixIsPartiallyDecodedIx(
  ix: PartiallyDecodedInstruction | ParsedInstruction,
): ix is PartiallyDecodedInstruction {
  return (ix as PartiallyDecodedInstruction).accounts !== undefined;
}

export function ixIsParsedIx(ix: PartiallyDecodedInstruction | ParsedInstruction): ix is ParsedInstruction {
  return (ix as ParsedInstruction).parsed !== undefined;
}

export function getParentProgramIdOfInnerIx(tx: Transaction, innerIx: ParsedInnerInstruction) {
  return tx.transaction.message.instructions[innerIx.index]?.programId;
}
