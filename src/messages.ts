import type {
  Account,
  IAccountMessage,
  IInstructionMessage,
  Instruction,
  ITransactionMessage,
  KeyAccountInfo,
  Transaction,
} from "@lib/ingestor-sdk";
import * as web3 from "@solana/web3.js";

export function createTxMessage(tx: Transaction, con: web3.Connection): ITransactionMessage {
  return {
    transaction: tx,
    //TODO: implement
    getAccountsDataBefore: () => {
      throw "not implemented";
    },
    getAccountsDataAfter: async () => {
      const keys = tx.transaction.message.accountKeys.map((a) => a.pubkey.toString());
      const accts = await con.getMultipleAccountsInfo(keys.map((a) => new web3.PublicKey(a)));
      const resp: KeyAccountInfo[] = keys.map((a, i) => ({ account: accts[i], key: a }));
      return resp;
    },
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
  };
}

export function createAcctMessage(acct: Account): IAccountMessage {
  return {
    account: acct,
  };
}
