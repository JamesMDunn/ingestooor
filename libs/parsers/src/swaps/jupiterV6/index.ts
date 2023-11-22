// Intentional disable for code readability
// Verify ix account indicies against V6 IDL if there is a supposed mismatch
/* eslint-disable @typescript-eslint/no-non-null-assertion */

import type { BN, Event } from "@coral-xyz/anchor";
import { BorshCoder, utils as anchorUtils } from "@coral-xyz/anchor";
import type {
  Column,
  FlattenedIxUnion,
  InnerIxWithIndex,
  ITransactionMessage,
  ITransactionParser,
  SchemaRows,
} from "@lib/ingestor-sdk";
import {
  BaseParser,
  getTokenAccountDataByKey,
  getTokenAccountDatasByKeys,
  ixIsPartiallyDecodedIx,
} from "@lib/ingestor-sdk";
import { decodeInstruction, getAllRelatedInstructions } from "@lib/ingestor-sdk/utils/instructions";
import type { StringifyPubkeys } from "@lib/ingestor-sdk/utils/types";
import { TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID } from "@solana/spl-token";
import { type PartiallyDecodedInstruction } from "@solana/web3.js";

import { type SwapRow, SwapSchemaRows } from "../schema";
import type { JupiterV6 } from "./IDL";
import { JupiterV6IDL } from "./IDL";

type Side = {
  bid?: Record<string, never>;
  ask?: Record<string, never>;
};

type Swap = {
  saber?: Record<string, never>;
  saberAddDecimalsDeposit?: Record<string, never>;
  saberAddDecimalsWithdraw?: Record<string, never>;
  tokenSwap?: Record<string, never>;
  sencha?: Record<string, never>;
  step?: Record<string, never>;
  cropper?: Record<string, never>;
  raydium?: Record<string, never>;
  crema?: {
    aToB: boolean;
  };
  lifinity?: Record<string, never>;
  mercurial?: Record<string, never>;
  cykura?: Record<string, never>;
  serum?: {
    side: Side;
  };
  marinadeDeposit?: Record<string, never>;
  marinadeUnstake?: Record<string, never>;
  aldrin?: {
    side: Side;
  };
  aldrinV2?: {
    side: Side;
  };
  whirlpool?: {
    aToB: boolean;
  };
  invariant?: {
    xToY: boolean;
  };
  meteora?: Record<string, never>;
  gooseFx?: Record<string, never>;
  deltaFi?: {
    stable: boolean;
  };
  balansol?: Record<string, never>;
  marcopolo?: {
    xToY: boolean;
  };
  dradex?: {
    side: Side;
  };
  lifinityV2?: Record<string, never>;
  raydiumClmm?: Record<string, never>;
  openbook?: {
    side: Side;
  };
  phoenix?: {
    side: Side;
  };
  symmetry?: {
    fromTokenId: BN;
    toTokenId: BN;
  };
  tokenSwapV2?: Record<string, never>;
  heliumTreasuryManagementRedeemV0?: Record<string, never>;
  atakeDexStakeWrappedSol?: Record<string, never>;
  stakeDexSwapViaStake?: {
    brideStakeSeed: number;
  };
  gooseFXV2?: Record<string, never>;
  perps?: Record<string, never>;
  perpsAddLiquidity?: Record<string, never>;
  perpsRemoveLiquidity?: Record<string, never>;
  meteoraDlmm?: Record<string, never>;
};

type RoutePlanStep = {
  swap: Swap;
  percent: number;
  inputIndex: number;
  outputIndex: number;
};

type RouteIx = {
  routePlan: RoutePlanStep[];
  inAmount: BN;
  quotedOutAmount: BN;
  slippageBps: number;
  platformFeeBps: number;
};

type RouteWithTokenLedger = {
  routePlan: RoutePlanStep[];
  inAmount: BN;
  quotedOutAmount: BN;
  slippageBps: number;
  platformFeeBps: number;
};

type SharedAccountsRoute = {
  id: number;
  routePlan: RoutePlanStep[];
  inAmount: BN;
  quotedOutAmount: BN;
  slippageBps: number;
  platformFeeBps: number;
};

type SharedAccountsRouteWithTokenLedger = {
  id: number;
  routePlan: RoutePlanStep[];
  inAmount: BN;
  quotedOutAmount: BN;
  slippageBps: number;
  platformFeeBps: number;
};

type SharedAccountsExactOutRoute = {
  id: number;
  routePlan: RoutePlanStep[];
  outAmount: BN;
  quotedInAmount: BN;
  slippageBps: number;
  platformFeeBps: number;
};

type SwapEvent = Event<JupiterV6["events"]["0"]>;

type FeeEvent = Event<JupiterV6["events"]["1"]>;

const JUP_V6_PROGRAM_ID = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4";

export class JupiterV6Parser extends BaseParser implements ITransactionParser {
  coder: BorshCoder;
  constructor() {
    super("Jupiter V6", [
      {
        program: TOKEN_PROGRAM_ID.toBase58(),
      },
      {
        program: TOKEN_2022_PROGRAM_ID.toBase58(),
      },
    ]);
    this.coder = new BorshCoder(JupiterV6IDL);
  }

  processTransaction(transaction: ITransactionMessage): SchemaRows<Column[]>[] {
    const allData: SchemaRows<Column[]>[] = [];
    const relatedInstructions = getAllRelatedInstructions(transaction, (ix) => this.ixPredicate(ix));
    const swapRows = this.parseSwapInstructions(transaction, relatedInstructions);
    const swapSchemaRows = new SwapSchemaRows(swapRows);
    allData.push(swapSchemaRows as SchemaRows<Column[]>);
    return allData;
  }

  ixPredicate(ix: FlattenedIxUnion): boolean {
    if (!ixIsPartiallyDecodedIx(ix) || ix.programId !== JUP_V6_PROGRAM_ID) {
      return false;
    }
    const decoded = this.coder.instruction.decode(ix.data, "base58");
    if (
      !!decoded &&
      (decoded.name === "route" ||
        decoded.name === "routeWithTokenLedger" ||
        decoded.name === "sharedAccountsRoute" ||
        decoded.name === "sharedAccountsRouteWithTokenLedger" ||
        decoded.name === "sharedAccountsExactOutRoute")
    ) {
      return true;
    }
    return false;
  }

  getSwapEvents(ixs: InnerIxWithIndex[]): SwapEvent[] {
    const events: SwapEvent[] = [];

    for (const iix of ixs) {
      if (iix.programId !== JUP_V6_PROGRAM_ID) {
        continue;
      }
      if (!("data" in iix)) {
        continue;
      }

      const ixData = anchorUtils.bytes.bs58.decode(iix.data);
      const eventData = anchorUtils.bytes.base64.encode(ixData.subarray(8));
      const event = this.coder.events.decode(eventData) as SwapEvent | FeeEvent;

      if (!event || !("amm" in event.data)) {
        continue;
      }

      events.push(event as SwapEvent);
    }
    return events;
  }

  getFeeEvents(ixs: InnerIxWithIndex[]): FeeEvent[] {
    const events: FeeEvent[] = [];

    for (const iix of ixs) {
      if (iix.programId !== JUP_V6_PROGRAM_ID) {
        continue;
      }
      if (!("data" in iix)) {
        continue;
      }

      const ixData = anchorUtils.bytes.bs58.decode(iix.data);
      const eventData = anchorUtils.bytes.base64.encode(ixData.subarray(8));
      const event = this.coder.events.decode(eventData) as SwapEvent | FeeEvent;

      if (!event || !("account" in event.data)) {
        continue;
      }

      events.push(event as FeeEvent);
    }
    return events;
  }

  parseSwapInstructions(tx: ITransactionMessage, ixs: InnerIxWithIndex[][]): SwapRow[] {
    const txSig = tx.transaction.transaction.signatures[0];
    const swapRows: SwapRow[] = [];
    for (const ixArr of ixs) {
      const events = this.getSwapEvents(ixArr);
      if (events.length === 0) {
        continue;
      }
      const feeEvents = this.getFeeEvents(ixArr);

      const outerIxIdx = ixArr[0]!.index;
      const partialDecodedSwapIx = tx.transaction.transaction.message.instructions[
        outerIxIdx
      ]! as StringifyPubkeys<PartiallyDecodedInstruction>;
      const decodedOuterIx = decodeInstruction<
        | RouteIx
        | RouteWithTokenLedger
        | SharedAccountsRoute
        | SharedAccountsRouteWithTokenLedger
        | SharedAccountsExactOutRoute
      >(partialDecodedSwapIx, this.coder, "base58");
      if (!decodedOuterIx) {
        this.logger.error("Failed to decode jup v6 instruction", partialDecodedSwapIx.data);
        continue;
      }
      let authority: string | undefined;
      let inMint: string | undefined;
      let outMint: string | undefined;
      let inAmount: string | undefined;
      let outAmount: string | undefined;

      let referring_platform: string | undefined;
      let referral_fee: string | undefined;
      let parent_amm_program: string | undefined;
      switch (
        decodedOuterIx.name as
          | "route"
          | "routeWithTokenLedger"
          | "sharedAccountsRoute"
          | "sharedAccountsRouteWithTokenLedger"
          | "sharedAccountsExactOutRoute"
      ) {
        case "route": {
          const ix = decodedOuterIx.data as RouteIx;

          const destinationATA = partialDecodedSwapIx.accounts[3]!;
          const inTokenAccount = partialDecodedSwapIx.accounts[2]!;
          const tokenAccountDatas = getTokenAccountDatasByKeys([destinationATA, inTokenAccount], tx, "preFirst");
          const authATA = tokenAccountDatas[destinationATA];
          const inATA = tokenAccountDatas[inTokenAccount];
          if (!authATA || !inATA || !authATA.owner) {
            this.logger.error("Missing token account data for jup v6 instruction", txSig);
            break;
          }

          authority = authATA.owner!;
          inMint = inATA.mint;
          outMint = partialDecodedSwapIx.accounts[5]!;
          inAmount = ix.inAmount.toString();
          const outEvent = this.getOutSwapEvent(events, outMint);
          if (!outEvent) {
            this.logger.error("Failed to find out event for swap", txSig);
            break;
          }
          outAmount = outEvent.data.outputAmount.toString();
          referring_platform = partialDecodedSwapIx.accounts[6];
          const feeEvent = feeEvents.find((e) => e.data.account.toBase58() === referring_platform);
          if (!feeEvent) {
            break;
          }
          referral_fee = feeEvent.data.amount.toString();
          break;
        }
        case "routeWithTokenLedger": {
          const destinationATA = partialDecodedSwapIx.accounts[4]!;
          const inATA = partialDecodedSwapIx.accounts[2]!;
          const tokenAccountDatas = getTokenAccountDatasByKeys([destinationATA, inATA], tx, "preFirst");
          const authATA = tokenAccountDatas[destinationATA];
          const inTokenAccount = tokenAccountDatas[inATA];
          if (!authATA || !inTokenAccount || !authATA.owner) {
            this.logger.error("Missing token account data for jup v6 instruction", txSig);
            break;
          }
          authority = authATA.owner!;
          inMint = inTokenAccount.mint;
          outMint = partialDecodedSwapIx.accounts[5]!;
          const ix = decodedOuterIx.data as RouteWithTokenLedger;
          inAmount = ix.inAmount.toString();
          const outEvent = this.getOutSwapEvent(events, outMint);
          if (!outEvent) {
            this.logger.error("Failed to find out event for swap", txSig);
            break;
          }
          outAmount = outEvent.data.outputAmount.toString();
          referring_platform = partialDecodedSwapIx.accounts[6];
          const feeEvent = feeEvents.find((e) => e.data.account.toBase58() === referring_platform);
          if (!feeEvent) {
            break;
          }
          referral_fee = feeEvent.data.amount.toString();
          break;
        }
        case "sharedAccountsRouteWithTokenLedger": {
          const ix = decodedOuterIx.data as SharedAccountsRouteWithTokenLedger;
          const destinationATA = partialDecodedSwapIx.accounts[6]!;
          const tokenAccountData = getTokenAccountDataByKey(destinationATA, tx, "postFirst");
          if (!tokenAccountData || !tokenAccountData.owner) {
            this.logger.error("Missing token account data for jup v6 instruction", txSig);
            break;
          }
          authority = tokenAccountData.owner!;
          inMint = partialDecodedSwapIx.accounts[7]!;
          outMint = partialDecodedSwapIx.accounts[8]!;
          inAmount = ix.inAmount.toString();
          const outEvent = this.getOutSwapEvent(events, outMint);
          if (!outEvent) {
            this.logger.error("Failed to find out event for swap", txSig);
            break;
          }
          outAmount = outEvent.data.outputAmount.toString();
          referring_platform = partialDecodedSwapIx.accounts[9];
          const feeEvent = feeEvents.find((e) => e.data.account.toBase58() === referring_platform);
          if (!feeEvent) {
            break;
          }
          referral_fee = feeEvent.data.amount.toString();
          break;
        }
        case "sharedAccountsRoute": {
          const ix = decodedOuterIx.data as SharedAccountsRoute;
          const destinationATA = partialDecodedSwapIx.accounts[6]!;
          const tokenAccountData = getTokenAccountDataByKey(destinationATA, tx, "postFirst");
          if (!tokenAccountData || !tokenAccountData.owner) {
            this.logger.error("Missing token account data for jup v6 instruction", txSig);
            break;
          }
          authority = tokenAccountData.owner!;
          inMint = partialDecodedSwapIx.accounts[7]!;
          outMint = partialDecodedSwapIx.accounts[8]!;
          inAmount = ix.inAmount.toString();
          const outEvent = this.getOutSwapEvent(events, outMint);
          if (!outEvent) {
            this.logger.error("Failed to find out event for swap", txSig);
            break;
          }
          outAmount = outEvent.data.outputAmount.toString();
          referring_platform = partialDecodedSwapIx.accounts[9];
          const feeEvent = feeEvents.find((e) => e.data.account.toBase58() === referring_platform);
          if (!feeEvent) {
            break;
          }
          referral_fee = feeEvent.data.amount.toString();
          break;
        }
        case "sharedAccountsExactOutRoute": {
          const ix = decodedOuterIx.data as SharedAccountsExactOutRoute;
          const destinationATA = partialDecodedSwapIx.accounts[6]!;
          const tokenAccountData = getTokenAccountDataByKey(destinationATA, tx, "postFirst");
          if (!tokenAccountData || !tokenAccountData.owner) {
            this.logger.error("Missing token account data for jup v6 instruction", txSig);
            break;
          }
          authority = tokenAccountData.owner!;
          inMint = partialDecodedSwapIx.accounts[7]!;
          outMint = partialDecodedSwapIx.accounts[8]!;
          outAmount = ix.outAmount.toString();
          const inEvent = this.getInSwapEvent(events, inMint);
          if (!inEvent) {
            this.logger.error("Failed to find in event for swap", txSig);
            break;
          }
          inAmount = inEvent.data.inputAmount.toString();
          referring_platform = partialDecodedSwapIx.accounts[9];
          const feeEvent = feeEvents.find((e) => e.data.account.toBase58() === referring_platform);
          if (!feeEvent) {
            break;
          }
          referral_fee = feeEvent.data.amount.toString();
          break;
        }
        default:
          this.logger.error("Unknown jup v6 instruction:", decodedOuterIx.name);
          continue;
      }

      if (!authority || !inMint || !outMint || !inAmount || !outAmount) {
        this.logger.error("Failed to parse jup v6 instruction", decodedOuterIx);
        continue;
      }

      swapRows.push([
        JUP_V6_PROGRAM_ID,
        authority,
        inMint,
        outMint,
        inAmount,
        outAmount,
        referring_platform,
        referral_fee,
        parent_amm_program,
      ]);
    }

    return swapRows;
  }

  getOutSwapEvent(events: SwapEvent[], outMint: string): SwapEvent | undefined {
    // Search backwards and find the SwapEvent that has outputMint = outMint
    for (let i = events.length - 1; i >= 0; i--) {
      const e = events[i]!;
      if (e.data.outputMint.toBase58() === outMint) {
        return e;
      }
    }
    return undefined;
  }

  getInSwapEvent(events: SwapEvent[], inMint: string): SwapEvent | undefined {
    // Find the SwapEvent that has inputMint = inMint
    return events.find((e) => e.data.inputMint.toBase58() === inMint);
  }
}
