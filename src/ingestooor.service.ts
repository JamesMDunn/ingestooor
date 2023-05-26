import { Nack, RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import type { Column, IParser, QueryRowFromColumns, Schema, SchemaRows } from "@lib/ingestor-sdk";
import { Account, DLQException, Instruction, RequeueException, Transaction } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";
import { ConsumeMessage } from "amqplib";

import { ParserManager } from "./parser_lookup";
import { DataWriter } from "./data_writer";

type RunPending = [IParser, Promise<SchemaRows<Column[]>[]>];
type RunResult = [IParser, PromiseSettledResult<SchemaRows<Column[]>[]>];
type RunError = [IParser, PromiseRejectedResult];

@Injectable()
export class IngestooorService {
  constructor(private parserManager: ParserManager, private dataWriter: DataWriter) { }
  private logger: Logger = new Logger(IngestooorService.name);

  @RabbitSubscribe({ name: "transaction" })
  async receiveTransaction(tx: Transaction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveTransaction");

    const parsers = this.parserManager.getByTransaction(tx);
    this.logger.verbose(
      `parsers for tx ${tx.transaction.signatures[0]}: ${parsers.map((a) => `${a.name}`).join(", ")}`,
    );
    if (parsers.length === 0) {
      this.logger.verbose(`no parsers for tx ${tx.transaction.signatures[0]}`);
      return;
    }
    const msg = createTxMessage(tx);
    const pendings = parsers.map((a) => {
      try {
        return [a, a.processTransaction(msg)] as RunPending;
        //even tho processTransaction is async, it can throw
        //before it returns a promise if the method isn't async
        //and instead returns a promise at the end!
      } catch (e) {
        //force to be instance of error
        if (!(e instanceof Error)) {
          e = new Error(e?.toString());
        }
        //wrap any error in a promise (a RejectedPromiseResult)
        return [a, Promise.reject(e)] as RunPending
      }
    });
    this.logger.debug(`running parsers for tx ${tx.transaction.signatures[0]}`);
    //wait for all to complete
    const settled = await Promise.allSettled(pendings.map((a) => a[1]));
    //create a parser -> result list
    const results = zip(
      pendings.map((a) => a[0]),
      settled,
    ) as RunResult[];
    //check for errors
    const errs = results.filter((a) => a[1].status === "rejected") as RunError[];
    if (errs.length > 0) {
      this.logger.verbose(`errors tx ${tx.transaction.signatures[0]}: ${errs.length}`);
      this.logger.error(`errors tx ${tx.transaction.signatures[0]}: ${errs.map((a) => a[1].reason)}`);

      const requeueErrors = errs.filter((a) => a[1].reason instanceof RequeueException);
      if (requeueErrors.length > 0) {
        this.logger.error(`Requeue errors from parser(s): ${requeueErrors.map((a) => a[0].name).join(", ")} for tx ${tx.transaction.signatures[0]}`);
        if (amqpMsg.fields.redelivered) {
          this.logger.error("RequeueException, already redelivered, dlqueueing");
          return new Nack(false);
        } else {
          this.logger.error("RequeueException, requeueing");
          return new Nack(true);
        }
      }
      const dlqErrors = errs.filter((a) => a[1].reason instanceof DLQException);
      if (dlqErrors) {
        this.logger.error(`DLQ errors from parser(s): ${dlqErrors.map((a) => a[0].name).join(", ")} for tx ${tx.transaction.signatures[0]}`);
        this.logger.error("DLQException, dlqueueing");
        return new Nack(false);
      }
    }
    this.logger.log(`successful parse for tx ${tx.transaction.signatures[0]}`);

    //get all the results
    const dataResults = results
      .flatMap((a) => (a[1] as PromiseFulfilledResult<SchemaRows<Column[]>[]>).value);

    //check if any results
    if (dataResults.length === 0 || dataResults.every((a) => a.rows.length === 0)) {
      this.logger.debug(`no data for tx ${tx.transaction.signatures[0]}`);
      return undefined;
    }

    //create schema to data map
    const schemaDataMap = new Map<Schema<Column[]>, QueryRowFromColumns<Column[]>[]>();
    for (const { schema, rows } of dataResults) {
      schemaDataMap.get(schema)?.push(...rows) ?? schemaDataMap.set(schema, rows);
    }

    //for each schema, write the data
    for (const [schema, rows] of schemaDataMap) {
      this.logger.debug(`schema ${schema.tableName} has ${rows.length} rows to write`);
    }
    if (!tx.blockTime) {
      this.logger.error(`tx ${tx.transaction.signatures[0]} has no blockTime`);
      return new Nack(false);
    }
    const blockTime = new Date(tx.blockTime * 1_000);
    this.logger.debug(`writing data for tx ${tx.transaction.signatures[0]} at blockTime ${blockTime.toISOString()}`);

    try {
      await this.dataWriter.writeData(blockTime, schemaDataMap);
    } catch (e) {
      this.logger.error(`error writing data for tx ${tx.transaction.signatures[0]}: ${e}`);
      return new Nack(true);
    }

    this.logger.verbose("receiveTransaction fin");
  }

  @RabbitSubscribe({ name: "instruction" })
  async receiveInstruction(ix: Instruction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveInstruction");

    const parsers = this.parserManager.getByInstruction(ix);
    this.logger.verbose(
      `parsers for ix ${ix.program} slot ${ix.slot}: ${parsers.map((a) => `${a.name}`).join(", ")}`,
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
      `parsers for acct ${acct.key} slot ${acct.slot}: ${parsers.map((a) => `${a.name}`).join(", ")}`,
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

function zip<T, U>(a: T[], b: U[]): [T, U][] {
  return a.map((k, i) => [k, b[i] as U]);
}
