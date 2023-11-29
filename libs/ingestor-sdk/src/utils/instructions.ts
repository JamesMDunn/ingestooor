import type { BorshCoder } from "@coral-xyz/anchor";

import type { FlattenedIxUnion, ITransactionMessage } from "../types/messages";
import type { BorshDecodedInstruction, InnerIxWithIndex } from "../types/solana_types";
import { ixIsInnerIxWithIndex, ixIsPartiallyDecodedIx } from "./misc";

export type GroupedInstruction = {
  parentIx: FlattenedIxUnion;
  innerIxs: InnerIxWithIndex[];
};

/**
 * Finds all outer and inner instructions that satisfy the predicate,
 * groups them by their respective inner instructions, and returns them in an array for each.
 *
 * A secondary filter can be applied to the inner instructions
 *
 * @example
 * ```ts
 * // With this predicate, we can find all swap instructions, and therefore all spl-transfers (plus other ixs) made within each one
 * const predicate = (ix) => ix.programId === JUPITER_PROGRAM_ID && decodedIx.name === "swap";
 * ```
 * See more example usages in the Jupiter V6 Parser, where this enables us to look for more than one swap per txn,
 * then find all events for each swap instruction individually, as a simple scan for all events would be very difficult to parse
 *
 * @param transaction The transaction to search
 * @param predicate A predicate function that returns true for instructions you want to find
 * @param filter A secondary filter that can be applied to the inner instructions, defaults to ```() => true```
 */
export function getGroupedInstructions(
  tx: ITransactionMessage,
  predicate: (ix: FlattenedIxUnion) => boolean,
  filter: (ix: InnerIxWithIndex) => boolean = () => true,
) {
  type SatisfyingIxs = {
    ix: FlattenedIxUnion;
    arrIdx: number;
  };

  const flattened = tx.getFlattenedInstructions();
  const satisfyingIxs = flattened.reduce<SatisfyingIxs[]>((acc, ix, arrIdx) => {
    if (!predicate(ix)) {
      return acc;
    }
    acc.push({
      ix,
      arrIdx,
    });
    return acc;
  }, []);

  const result: GroupedInstruction[] = [];
  for (const satisfyingIx of satisfyingIxs) {
    const { arrIdx, ix } = satisfyingIx;
    const groupedIx: GroupedInstruction = {
      parentIx: ix,
      innerIxs: [],
    };
    if (!ixIsInnerIxWithIndex(ix)) {
      // If satisfyingIx is an outer, just grab every ix with the same arrIdx, and filter
      groupedIx.innerIxs = flattened.filter(
        (flattenedIx): flattenedIx is InnerIxWithIndex =>
          ixIsInnerIxWithIndex(flattenedIx) && flattenedIx.index === arrIdx && filter(flattenedIx),
      );
    } else {
      // Otherwise, walk through the flattened array, starting from arrIdx + 1, until we find an inner ix with a stack height less than or equal
      // to this satisfyingIx's stack height. Push all ixs that satisfy the filter
      for (let i = arrIdx + 1; i < flattened.length; i++) {
        const innerIx = flattened[i] as InnerIxWithIndex;
        if (innerIx.stackHeight <= ix.stackHeight) {
          break;
        }
        if (filter(innerIx)) {
          groupedIx.innerIxs.push(innerIx);
        }
      }
      result.push(groupedIx);
    }
  }
  return result;
}

export function decodeInstruction<T>(
  ix: FlattenedIxUnion,
  coder: BorshCoder,
  encoding: "hex" | "base58" = "base58",
): BorshDecodedInstruction<T> | null {
  if (!ixIsPartiallyDecodedIx(ix)) {
    return null;
  }
  const decoded = coder.instruction.decode(ix.data, encoding);
  if (!decoded) {
    return null;
  }
  return decoded as BorshDecodedInstruction<T>;
}
