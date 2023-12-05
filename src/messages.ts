import type {
  Account,
  IAccountMessage,
  IInstructionMessage,
  Instruction,
  ISlotStatisticsMessage,
  ITransactionMessage,
  SlotStatistics,
  Transaction,
} from "@lib/ingestor-sdk";
import type * as web3 from "@solana/web3.js";
import { decompress } from "zstd.ts";

export function createTxMessage(tx: Transaction, _con: web3.Connection): ITransactionMessage {
  return {
    transaction: tx,
    getAccountsDataBefore: async () => {
      const datumP = tx.meta.preDatum.map(async (a) => {
        if (a === null) {
          return null;
        }
        const b = Buffer.from(a, "base64");
        const c = await decompress({ input: b });
        return c;
      });
      const datum = await Promise.all(datumP);
      const resp = tx.transaction.message.accountKeys.map((a, i) => {
        return {
          key: a.pubkey.toString(),
          data: datum[i],
        };
      });
      return resp;
    },
    getAccountsDataAfter: async () => {
      const datumP = tx.meta.postDatum.map(async (a) => {
        if (a === null) {
          return null;
        }
        const b = Buffer.from(a, "base64");
        const c = await decompress({ input: b });
        return c;
      });
      const datum = await Promise.all(datumP);
      const resp = tx.transaction.message.accountKeys.map((a, i) => {
        return {
          key: a.pubkey.toString(),
          data: datum[i],
        };
      });
      return Promise.resolve(resp);
    },
    getAccountDataBefore: async (key: string) => {
      const idx = tx.transaction.message.accountKeys.findIndex((a) => a.pubkey.toString() === key);
      const rawData = tx.meta.preDatum[idx];
      if (!rawData) {
        return Promise.resolve(null);
      }
      const b = Buffer.from(rawData, "base64");
      const c = await decompress({ input: b });
      return c;
    },
    getAccountDataAfter: async (key: string) => {
      const idx = tx.transaction.message.accountKeys.findIndex((a) => a.pubkey.toString() === key);
      const rawData = tx.meta.postDatum[idx];
      if (!rawData) {
        return Promise.resolve(null);
      }
      const b = Buffer.from(rawData, "base64");
      const c = await decompress({ input: b });
      return c;
    },
    getFlattenedInstructions: () => {
      const outerIxs = tx.transaction.message.instructions;
      const innerIxs =
        tx.meta.innerInstructions?.map((ix) => ix.instructions.map((ix2) => ({ ...ix2, index: ix.index }))).flat() ??
        [];
      return outerIxs.concat(innerIxs);
    },
  };
}

export function createSlotStatisticsMessage(ss: SlotStatistics): ISlotStatisticsMessage {
  return {
    slotStatistics: ss,
  };
}

export function createIxMessage(ix: Instruction, _con: web3.Connection): IInstructionMessage {
  return {
    instruction: ix,
    //TODO: implement
    getAccountsDataBefore: () => {
      throw "not implemented";
    },
    getAccountsDataAfter: () => {
      throw "not implemented";
    },
    getAccountDataBefore: (_key: string) => {
      throw "not implemented";
    },
    getAccountDataAfter: (_key: string) => {
      throw "not implemented";
    },
  };
}

export function createAcctMessage(acct: Account): IAccountMessage {
  return {
    account: acct,
  };
}
