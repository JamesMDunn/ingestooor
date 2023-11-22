import type { BorshCoder } from "@coral-xyz/anchor";

import type { FlattenedIxUnion, ITransactionMessage } from "../types/messages";
import type { BorshDecodedInstruction, InnerIxWithIndex } from "../types/solana_types";
import { ixIsInnerIxWithIndex, ixIsPartiallyDecodedIx } from "./misc";

/**
 * Loops through all instructions, finds one that satisfies the predicate. (Not included in return result)
 *
 * Then gets all related instructions to each of those instructions.
 *
 * Pseudocode example usage:
 * ```ts
 * // With this predicate, we can find all swap instructions, and therefore all spl-transfers made within it will be returned.
 * const predicate = (ix) => ix.programId === JUPITER_PROGRAM_ID && decodedIx.name === "swap";
 * ```
 */
export function getAllRelatedInstructions(
  transaction: ITransactionMessage,
  predicate: (ix: FlattenedIxUnion) => boolean,
  filter: (ix: InnerIxWithIndex) => boolean = () => true,
) {
  const result: InnerIxWithIndex[][] = [];
  // Flattened: [outer, outer,..., inner, inner]
  const flattenedIxs = transaction.getFlattenedInstructions();
  // Get all outer instructions that satisfy the predicate, plus outers for inners that satisfy the predicate
  const outerIxs = flattenedIxs.reduce<
    {
      ix: FlattenedIxUnion;
      arrIndex: number;
    }[]
  >((acc, ix, idx, arr) => {
    const outerIxIndex = (ix as InnerIxWithIndex).index ?? idx;
    const outerIxAlreadyExists = acc.some((ix) => ix.arrIndex === outerIxIndex);
    if (predicate(ix) && !outerIxAlreadyExists) {
      acc.push({
        // Guaranteed above
        // eslint-disable-next-line @typescript-eslint/no-non-null-assertion
        ix: arr[outerIxIndex]!,
        arrIndex: outerIxIndex,
      });
    }
    return acc;
  }, []);

  for (const swapIx of outerIxs) {
    // This will give us the outer instruction that relates to this
    const thisIxIndex = (swapIx.ix as InnerIxWithIndex).index ?? swapIx.arrIndex;
    const relatedIxs: InnerIxWithIndex[] = [];

    for (const ix of flattenedIxs) {
      if (ixIsInnerIxWithIndex(ix) && ix.index === thisIxIndex && filter(ix)) {
        relatedIxs.push(ix);
      }
    }

    result.push(relatedIxs);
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
