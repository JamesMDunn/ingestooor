import { Nack, RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import type { Column, IParser, IParserT, QueryRowFromColumns, Schema } from "@lib/ingestor-sdk";
import { Account, DLQException, Instruction, RequeueException, Transaction } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";
import { ConsumeMessage } from "amqplib";

import { ParserManager } from "./parser_lookup";

type RunPending = [IParserT<Column[]>, Promise<QueryRowFromColumns<Column[]>[]>];
type RunResult = [IParserT<Column[]>, PromiseSettledResult<QueryRowFromColumns<Column[]>[]>];
type RunError = [IParserT<Column[]>, PromiseRejectedResult];
type Result = [IParserT<Column[]>, QueryRowFromColumns<Column[]>[]];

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
    if (parsers.length === 0) {
        this.logger.debug(`no parsers for tx ${tx.transaction.signatures[0]}`);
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

      if (errs.some((a) => a[1].reason instanceof RequeueException)) {
        if (amqpMsg.fields.redelivered) {
            this.logger.error("RequeueException, already redelivered, dlqueueing");
            return new Nack(false);
        } else {
            this.logger.error("RequeueException, requeueing");
            return new Nack(true);
        }
      } else if (errs.some((a) => a[1].reason instanceof DLQException)) {
        this.logger.error("DLQException, dlqueueing");
        return new Nack(false);
      }
    }
    this.logger.debug(`successful parse for tx ${tx.transaction.signatures[0]}`);

    //get all the results
    const dataResults = results
        .filter((a) => (a[1] as PromiseFulfilledResult<QueryRowFromColumns<Column[]>[]>).value.length > 0)
        .map((a) => [a[0], (a[1] as PromiseFulfilledResult<QueryRowFromColumns<Column[]>[]>).value]) as Result[];
    
    if (dataResults.length === 0) {
        this.logger.debug(`no data for tx ${tx.transaction.signatures[0]}`);
        return;
    }

    //create schema to data map
    const schemaDataMap = new Map<Schema<Column[]>, QueryRowFromColumns<Column[]>[]>();
    for (const [parser, data] of dataResults) {
        const schema = parser.schema;
        schemaDataMap.get(schema)?.push(...data) ?? schemaDataMap.set(schema, data);
    }

    //for each schema, write the data
    for (const [schema, data] of schemaDataMap) {
        this.logger.debug(`writing schema ${schema.tableName} with ${data.length} rows`);
        //await dataWriter.write(schema, data);
    }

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

function zip<T, U>(a: T[], b: U[]): [T, U][] {
  return a.map((k, i) => [k, b[i] as U]);
}
