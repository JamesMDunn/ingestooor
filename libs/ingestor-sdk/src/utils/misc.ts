import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import type {
  ParsedInnerInstruction,
  ParsedInstruction,
  PartiallyDecodedInstruction,
  TokenBalance,
} from "@solana/web3.js";
import BigNumber from "bignumber.js";

import type { FlattenedIxUnion, ITransactionMessage } from "../types/messages";
import type { InnerIxWithIndex, Transaction } from "../types/solana_types";
import type { StringifyPubkeys } from "./types";

export const TOKEN_PROGRAM_STRING = TOKEN_PROGRAM_ID.toBase58();
export const TOKEN_2022_PROGRAM_STRING = TOKEN_2022_PROGRAM_ID.toBase58();

export function getTotalTransferAmountsForPubkey(
  ixs: FlattenedIxUnion[],
  txn: ITransactionMessage,
  key: string,
  mint: string,
  direction: "received" | "sent",
) {
  const transferTypes = ["transfer", "transferChecked", "mintTo", "mintToChecked", "burn", "burnChecked"] as const;

  let tokenBalance = new BigNumber(0);
  for (const ix of ixs) {
    if (!ixIsParsedIx(ix) || !transferTypes.includes(ix.parsed.type)) {
      continue;
    }

    let source: string | undefined;
    let destination: string | undefined;
    if (ix.parsed.type === "transfer" || ix.parsed.type === "transferChecked") {
      source = ix.parsed.info.source;
      destination = ix.parsed.info.destination;
    } else if (ix.parsed.type === "mintTo" || ix.parsed.type === "mintToChecked") {
      destination = ix.parsed.info.account;
    } else if (ix.parsed.type === "burn" || ix.parsed.type === "burnChecked") {
      source = ix.parsed.info.source;
    }

    const sourceATA = source ? getTokenAccountDataByKey(source, txn) : undefined;
    const destinationATA = destination ? getTokenAccountDataByKey(destination, txn) : undefined;
    const mintCompareAcct = sourceATA ?? destinationATA;
    if (
      mintCompareAcct?.mint !== mint ||
      (sourceATA && sourceATA.owner === undefined) ||
      (destinationATA && destinationATA.owner === undefined)
    ) {
      continue;
    }

    let transferAmount: BigNumber.Value = 0;
    let amount: BigNumber.Value = 0;
    switch (ix.parsed.type as (typeof transferTypes)[number]) {
      case "transfer": {
        amount = ix.parsed.info.amount;
        break;
      }
      case "transferChecked": {
        amount = ix.parsed.info.tokenAmount.amount;
        break;
      }
      case "mintTo": {
        amount = ix.parsed.info.amount;
        break;
      }
      case "mintToChecked": {
        amount = ix.parsed.info.tokenAmount.amount;
        break;
      }
      case "burn": {
        amount = ix.parsed.info.amount;
        break;
      }
      case "burnChecked": {
        amount = ix.parsed.info.tokenAmount.amount;
        break;
      }
    }

    if (
      (direction === "received" && destinationATA?.owner === key) ||
      (direction === "sent" && sourceATA?.owner === key)
    ) {
      transferAmount = BigNumber(amount);
    }

    tokenBalance = tokenBalance.plus(transferAmount);
  }
  return tokenBalance;
}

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

  let preAndPostBalances: StringifyPubkeys<TokenBalance>[];
  switch (strategy) {
    case "preFirst":
      preAndPostBalances =
        tx.transaction.meta.preTokenBalances?.concat(tx.transaction.meta.postTokenBalances ?? []) ?? [];
      break;
    case "postFirst":
      preAndPostBalances =
        tx.transaction.meta.postTokenBalances?.concat(tx.transaction.meta.preTokenBalances ?? []) ?? [];
      break;
  }

  const accData = preAndPostBalances.find((b) => b.accountIndex === acctIdx);
  if (accData) {
    return accData;
  }

  const flattened = tx.getFlattenedInstructions();
  const ixData = findTemporaryATADataByKey(flattened, key);
  if (ixData) {
    return {
      ...ixData,
      accountIndex: acctIdx,
      uiTokenAmount: {
        amount: "0",
        decimals: 0,
        uiAmount: 0,
      },
    };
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

  let preAndPostBalances: StringifyPubkeys<TokenBalance>[];
  switch (strategy) {
    case "preFirst":
      preAndPostBalances =
        tx.transaction.meta.preTokenBalances?.concat(tx.transaction.meta.postTokenBalances ?? []) ?? [];
      break;
    case "postFirst":
      preAndPostBalances =
        tx.transaction.meta.postTokenBalances?.concat(tx.transaction.meta.preTokenBalances ?? []) ?? [];
      break;
  }
  const flattened = tx.getFlattenedInstructions();
  const accDatas = Object.entries(indicies).reduce<{
    [acct: string]: StringifyPubkeys<TokenBalance>;
  }>((acc, [key, idx]) => {
    const accData = preAndPostBalances.find((b) => b.accountIndex === idx);
    if (accData) {
      acc[key] = accData;
    } else {
      const ixData = findTemporaryATADataByKey(flattened, key);
      if (ixData) {
        acc[key] = {
          ...ixData,
          accountIndex: idx,
          uiTokenAmount: {
            amount: "0",
            decimals: 0,
            uiAmount: 0,
          },
        };
      }
    }
    return acc;
  }, {});
  return accDatas;
}

export function findTemporaryATADataByKey(flattenedIxs: FlattenedIxUnion[], key: string) {
  for (const ix of flattenedIxs) {
    const isValidIx =
      ixIsParsedIx(ix) &&
      (ix.programId === TOKEN_PROGRAM_STRING || ix.programId === TOKEN_2022_PROGRAM_STRING) &&
      ix.parsed.type.startsWith("initializeAccount");
    if (!isValidIx) {
      continue;
    }

    const { account, mint, owner } = ix.parsed.info;
    if (account === key) {
      return {
        mint,
        owner,
      };
    }
  }
}
