import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type {
  ParsedInnerInstruction,
  ParsedInstruction,
  PartiallyDecodedInstruction,
  TokenBalance,
} from "@solana/web3.js";

import type { FlattenedIxUnion, ITransactionMessage } from "../types/messages";
import type { InnerIxWithIndex, Transaction } from "../types/solana_types";
import type { StringifyPubkeys } from "./types";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function stringify(obj: any): string {
  return JSON.stringify(obj, (key, value) => (typeof value === "bigint" ? value.toString() : value), 2);
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export function ixIsInnerIxWithIndex(ix: FlattenedIxUnion): ix is InnerIxWithIndex {
  return (ix as InnerIxWithIndex).index !== undefined;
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

/**
 * **Do not use this function to get token balances!!! These are only for mint and owner info**
 */
export function getTokenAccountDataByKey(
  key: string,
  tx: ITransactionMessage,
  strategy: "preFirst" | "postFirst" = "preFirst",
): StringifyPubkeys<TokenBalance> | undefined {
  // Get index of the token account
  const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey === key);
  if (acctIdx === -1) {
    return undefined;
  }

  let firstIter = tx.transaction.meta.preTokenBalances ?? [];
  let lastIter = tx.transaction.meta.postTokenBalances ?? [];
  switch (strategy) {
    case "preFirst":
      break;
    case "postFirst":
      firstIter = tx.transaction.meta.postTokenBalances ?? [];
      lastIter = tx.transaction.meta.preTokenBalances ?? [];
      break;
  }
  const preAndPostBalances = firstIter.concat(lastIter);

  const accData = preAndPostBalances.find((b) => b.accountIndex === acctIdx);
  if (accData) {
    return accData;
  }

  // Else search through tx for ata creation
  for (const ix of tx.getFlattenedInstructions()) {
    const isValidIx =
      ixIsParsedIx(ix) &&
      (ix.programId === TOKEN_PROGRAM_ID.toBase58() || ix.programId === TOKEN_2022_PROGRAM_ID.toBase58()) &&
      ix.parsed.type.startsWith("initializeAccount");
    if (!isValidIx) {
      continue;
    }

    const { account, mint, owner } = ix.parsed.info;
    if (account === key) {
      return {
        accountIndex: acctIdx,
        mint,
        owner,
        uiTokenAmount: {
          amount: "0",
          decimals: 0,
          uiAmount: 0,
        },
      };
    }
  }
}

/**
 * **Do not use this function to get token balances!!! These are only for mint and owner info**
 */
export function getTokenAccountDatasByKeys(
  keys: string[],
  tx: ITransactionMessage,
  strategy: "preFirst" | "postFirst" = "preFirst",
): { [acct: string]: StringifyPubkeys<TokenBalance> } {
  const indicies = keys.reduce<{ [acct: string]: number }>((acc, key) => {
    const acctIdx = tx.transaction.transaction.message.accountKeys.findIndex((k) => k.pubkey === key);
    if (acctIdx !== -1) {
      acc[key] = acctIdx;
    }
    return acc;
  }, {});

  let firstIter = tx.transaction.meta.preTokenBalances ?? [];
  let lastIter = tx.transaction.meta.postTokenBalances ?? [];
  switch (strategy) {
    case "preFirst":
      break;
    case "postFirst":
      firstIter = tx.transaction.meta.postTokenBalances ?? [];
      lastIter = tx.transaction.meta.preTokenBalances ?? [];
      break;
  }
  const preAndPostBalances = firstIter.concat(lastIter);
  const flattened = tx.getFlattenedInstructions();
  const accDatas = Object.entries(indicies).reduce<{
    [acct: string]: StringifyPubkeys<TokenBalance>;
  }>((acc, [key, idx]) => {
    const accData = preAndPostBalances.find((b) => b.accountIndex === idx);
    if (accData) {
      acc[key] = accData;
    } else {
      // Find ata creation
      for (const ix of flattened) {
        const isValidIx =
          ixIsParsedIx(ix) &&
          (ix.programId === TOKEN_PROGRAM_ID.toBase58() || ix.programId === TOKEN_2022_PROGRAM_ID.toBase58()) &&
          ix.parsed.type.startsWith("initializeAccount");
        if (!isValidIx) {
          continue;
        }

        const { account, mint, owner } = ix.parsed.info;
        if (account === key) {
          acc[key] = {
            accountIndex: idx,
            mint,
            owner,
            uiTokenAmount: {
              amount: "0",
              decimals: 0,
              uiAmount: 0,
            },
          };
        }
      }
    }
    return acc;
  }, {});
  return accDatas;
}
