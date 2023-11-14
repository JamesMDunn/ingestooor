import type { ParsedInnerInstruction, ParsedInstruction, PartiallyDecodedInstruction } from "@solana/web3.js";

import type { Transaction } from "../types/solana_types";
import type { StringifyPubkeys } from "./types";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function stringify(obj: any): string {
  return JSON.stringify(obj, (key, value) => (typeof value === "bigint" ? value.toString() : value), 2);
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function ixIsPartiallyDecodedIx(
  ix: StringifyPubkeys<PartiallyDecodedInstruction | ParsedInstruction>,
): ix is StringifyPubkeys<PartiallyDecodedInstruction> {
  return (ix as StringifyPubkeys<PartiallyDecodedInstruction>).accounts !== undefined;
}

export function ixIsParsedIx(
  ix: StringifyPubkeys<PartiallyDecodedInstruction | ParsedInstruction>,
): ix is StringifyPubkeys<ParsedInstruction> {
  return (ix as StringifyPubkeys<ParsedInstruction>).parsed !== undefined;
}

export function getParentProgramIdOfInnerIx(tx: Transaction, innerIx: StringifyPubkeys<ParsedInnerInstruction>) {
  return tx.transaction.message.instructions[innerIx.index]?.programId;
}
