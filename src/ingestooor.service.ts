import { RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import { Account, Instruction, Transaction } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";
import { ConsumeMessage } from "amqplib";

import { ParserManager } from "./parser_lookup";

@Injectable()
export class IngestooorService {
  constructor(private parserManager: ParserManager) {}
  private logger: Logger = new Logger(IngestooorService.name);

  @RabbitSubscribe({ name: "transaction" })
  async receiveTransaction(tx: Transaction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveTransaction");

    const parsers = this.parserManager.getByTransaction(tx);
    this.logger.verbose(
      `parsers for tx ${tx.transaction.signatures[0]}: ${parsers.map((a) => `${a.group}:${a.name}`).join(", ")}`,
    );
    const msg = createTxMessage(tx);
    const data = parsers.flatMap(async (a) => a.processTransaction(msg));
    // await dataWriter.write(data);

    this.logger.verbose("receiveTransaction fin");
  }

  @RabbitSubscribe({ name: "instruction" })
  async receiveInstruction(ix: Instruction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveInstruction");

    const parsers = this.parserManager.getByInstruction(ix);
    this.logger.verbose(
      `parsers for ix ${ix.program} slot ${ix.slot}: ${parsers.map((a) => `${a.group}:${a.name}`).join(", ")}`,
    );
    const msg = createIxMessage(ix);
    const data = parsers.flatMap(async (a) => a.processInstruction(msg));
    // await dataWriter.write(data);

    this.logger.verbose("receiveInstruction fin");
  }

  @RabbitSubscribe({ name: "account" })
  async receiveAccount(acct: Account, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveAccount");

    const parsers = this.parserManager.getByAccount(acct);
    this.logger.verbose(
      `parsers for acct ${acct.key} slot ${acct.slot}: ${parsers.map((a) => `${a.group}:${a.name}`).join(", ")}`,
    );
    const msg = createAcctMessage(acct);
    const data = parsers.flatMap(async (a) => a.processAccount(msg));
    // await dataWriter.write(data);

    this.logger.verbose("receiveAccount fin");
  }
}

function createTxMessage(tx: Transaction) {
  return {
    transaction: tx,
    //TODO: implement
    getAccountsDataBefore: () => Promise.resolve([]),
    getAccountsDataAfter: () => Promise.resolve([]),
  };
}

function createIxMessage(ix: Instruction) {
  return {
    instruction: ix,
    //TODO: implement
    getAccountsDataBefore: async () => Promise.resolve([]),
    getAccountsDataAfter: async () => Promise.resolve([]),
  };
}

function createAcctMessage(acct: Account) {
  return {
    account: acct,
  };
}
