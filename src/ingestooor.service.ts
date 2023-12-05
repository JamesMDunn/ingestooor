import { Nack, RabbitSubscribe } from "@golevelup/nestjs-rabbitmq";
import type { Column, IParser, QueryRowFromColumns, Schema, SchemaRows } from "@lib/ingestor-sdk";
import { Account, DLQException, Instruction, RequeueException, SlotStatistics, Transaction } from "@lib/ingestor-sdk";
import { Injectable, Logger } from "@nestjs/common";
import { ConfigService } from "@nestjs/config";
import * as web3 from "@solana/web3.js";
import { ConsumeMessage } from "amqplib";

import { DataWriter } from "./data_writer";
import { createAcctMessage, createIxMessage, createSlotStatisticsMessage, createTxMessage } from "./messages";
import { ParserManager } from "./parser_lookup";
import { zip } from "./utils";

type RunPending = [IParser, Promise<SchemaRows<Column[]>[]>];
type RunResult = [IParser, PromiseSettledResult<SchemaRows<Column[]>[]>];
type RunError = [IParser, PromiseRejectedResult];

@Injectable()
export class IngestooorService {
  constructor(
    private parserManager: ParserManager,
    private dataWriter: DataWriter,
    private connection: web3.Connection,
    config: ConfigService,
  ) {
    this.noConfirmooor = config.get<boolean>("NO_CONFIRMOOOR") ?? false;
  }
  private logger: Logger = new Logger(IngestooorService.name);
  private noConfirmooor: boolean;

  @RabbitSubscribe({ name: "transaction" })
  async receiveTransaction(tx: Transaction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveTransaction");

    const id = tx?.transaction?.signatures[0] ?? "unknown";

    if (tx?.meta.err) {
      //consume this message
      this.logger.error(`I didn't think errored txs hit geyser...  -Dana.  tx ${id} has err: ${tx.meta.err}`);
      return;
    }

    //result will be undefined on success or a Nack type
    const result = await this.translateQueueExceptionToNack(
      async () => {
        //get parsers
        const parsers = this.parserManager.getByTransaction(tx);
        if (parsers.length === 0) {
          this.logger.verbose(`no parsers for ${id}`);
          return;
        }
        this.logger.verbose(`parsers for ${id}: ${parsers.map((a) => `${a.name}`).join(", ")}`);

        //validation
        if (!tx.blockTime) {
          if (this.noConfirmooor) {
            tx.blockTime = Date.now() / 1_000;
          } else {
            this.logger.warn(`tx ${id} has no blockTime`);
            return new Nack(false);
          }
        }
        const blockTime = new Date(tx.blockTime * 1_000);

        //create message
        const msg = createTxMessage(tx, this.connection);

        //get the results
        const dataResults = await this.getDataForMessage(
          msg,
          parsers,
          (parser, msg) => parser.processTransaction(msg),
          id,
        );

        //write the data
        await this.writeData(blockTime, dataResults, id);
      },
      id,
      amqpMsg.fields.redelivered,
    );

    this.logger.verbose("receiveTransaction fin");
    return result;
  }

  @RabbitSubscribe({ name: "slot_statistics" })
  async receiveSlotStats(slotStats: SlotStatistics, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveSlotStats");

    const id = slotStats.slot.toString();

    //result will be undefined on success or a Nack type
    const result = await this.translateQueueExceptionToNack(
      async () => {
        //validation
        if (!slotStats.blockTime) {
          if (this.noConfirmooor) {
            slotStats.blockTime = Date.now() / 1_000;
          } else {
            this.logger.warn(`slot ${id} has no blockTime`);
            return new Nack(false);
          }
        }
        const blockTime = new Date(slotStats.blockTime * 1_000);

        //get parsers
        const parsers = this.parserManager.getSlotStatisticsParsers();
        this.logger.verbose(`parsers for slot ${id}: ${parsers.map((a) => `${a.name}`).join(", ")}`);
        if (parsers.length === 0) {
          this.logger.verbose(`no parsers for ${id}`);
          return;
        }

        //create message
        const msg = createSlotStatisticsMessage(slotStats);

        //get the results
        const dataResults = await this.getDataForMessage(
          msg,
          parsers,
          (parser, msg) => parser.processSlotStatistics(msg),
          id,
        );

        //write the data
        await this.writeData(blockTime, dataResults, id);
      },
      id,
      amqpMsg.fields.redelivered,
    );

    this.logger.verbose("receiveSlotStats fin");
    return result;
  }

  @RabbitSubscribe({ name: "instruction" })
  async receiveInstruction(ix: Instruction, amqpMsg: ConsumeMessage) {
    this.logger.verbose("receiveInstruction");

    throw new Error("ix not implemented");

    const id = `${ix?.accounts[0]}-${ix.program}-${ix.slot}` ?? "unknown";

    //result will be undefined on success or a Nack type
    const result = await this.translateQueueExceptionToNack(
      async () => {
        //validation
        if (!ix.blockTime) {
          this.logger.error(`ix ${id} has no blockTime`);
          return new Nack(false);
        }
        const blockTime = new Date(ix.blockTime * 1_000);

        //get parsers
        const parsers = this.parserManager.getByInstruction(ix);
        this.logger.verbose(`parsers for ${id}: ${parsers.map((a) => `${a.name}`).join(", ")}`);
        if (parsers.length === 0) {
          this.logger.verbose(`no parsers for ${id}`);
          return;
        }

        //create message
        const msg = createIxMessage(ix, this.connection);

        //get the results
        const dataResults = await this.getDataForMessage(
          msg,
          parsers,
          (parser, msg) => parser.processInstruction(msg),
          id,
        );

        //write the data
        await this.writeData(blockTime, dataResults, id);
      },
      id,
      amqpMsg.fields.redelivered,
    );

    this.logger.verbose("receiveInstruction fin");
    return result;
  }

  @RabbitSubscribe({ name: "account" })
  async receiveAccount(acct: Account, amqpMsg: ConsumeMessage) {
    throw "not implemented";
    this.logger.verbose("receiveAccount");

    throw new Error("ix not implemented");

    const id = `${acct?.key}-${acct.slot}` ?? "unknown";

    //result will be undefined on success or a Nack type
    const result = await this.translateQueueExceptionToNack(
      async () => {
        //validation
        if (!acct.blockTime) {
          this.logger.error(`acct ${id} has no blockTime`);
          return new Nack(false);
        }
        const blockTime = new Date(acct.blockTime * 1_000);

        //get parsers
        const parsers = this.parserManager.getByAccount(acct);
        this.logger.verbose(`parsers for ${id}: ${parsers.map((a) => `${a.name}`).join(", ")}`);
        if (parsers.length === 0) {
          this.logger.verbose(`no parsers for ${id}`);
          return;
        }

        //create message
        const msg = createAcctMessage(acct);

        //get the results
        const dataResults = await this.getDataForMessage(msg, parsers, (parser, msg) => parser.processAccount(msg), id);

        //write the data
        await this.writeData(blockTime, dataResults, id);
      },
      id,
      amqpMsg.fields.redelivered,
    );

    this.logger.verbose("receiveAccount fin");
    return result;
  }

  async translateQueueExceptionToNack(
    fn: () => Promise<undefined | Nack>,
    id: string,
    redelivered: boolean,
  ): Promise<undefined | Nack> {
    try {
      await fn();
      return undefined;
    } catch (ex) {
      if (ex instanceof DLQException) {
        this.logger.error(`id ${id} DLQ: ${ex}`);
        return new Nack(false);
      } else if (ex instanceof RequeueException) {
        if (redelivered) {
          //we've already retried
          this.logger.error(`id ${id} wants reque but will DLQ: ${ex}`);
          return new Nack(false);
        } else {
          this.logger.error(`id ${id} requeue: ${ex}`);
          return new Nack(true);
        }
      } else {
        this.logger.error(`id ${id} error: ${ex}`);
        return new Nack(false);
      }
    }
  }

  //a generic method for parsing and executing a message
  //so that this logic of error handling and retry is always consistent
  async getDataForMessage<TMessage, TParser extends IParser>(
    msg: TMessage,
    parsers: TParser[],
    processor: (parser: TParser, msg: TMessage) => Promise<SchemaRows<Column[]>[]> | SchemaRows<Column[]>[],
    id: string,
  ): Promise<SchemaRows<Column[]>[]> {
    const pendings = parsers.map((parser) => {
      try {
        return [parser, processor(parser, msg)] as RunPending;
        //even tho processTransaction is async, it can throw
        //before it returns a promise if the method isn't async
        //and instead returns a promise at the end!
      } catch (e) {
        let err = e;
        //force to be instance of error
        if (!(e instanceof Error)) {
          err = new Error(e?.toString());
        }
        //wrap any error in a promise (a RejectedPromiseResult)
        return [parser, Promise.reject(err)] as RunPending;
      }
    });
    this.logger.debug(`running parsers for id ${id}`);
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
      this.logger.error(`errors id ${id}: ${errs.map((a) => a[1].reason).join(", ")}`);

      const requeueErrors = errs.filter((a) => a[1].reason instanceof RequeueException);
      if (requeueErrors.length > 0) {
        this.logger.error(
          `Requeue errors from parser(s): ${requeueErrors.map((a) => a[0].name).join(", ")} for id ${id}`,
        );
        if (!requeueErrors[0]) {
          throw new Error("unreachable");
        }
        //reuse first
        throw requeueErrors[0][1];
      }
      const dlqErrors = errs.filter((a) => a[1].reason instanceof DLQException);
      if (dlqErrors.length > 0) {
        this.logger.error(`DLQ errors from parser(s): ${dlqErrors.map((a) => a[0].name).join(", ")} for id ${id}`);
        if (!dlqErrors[0]) {
          throw new Error("unreachable");
        }
        //reuse first
        throw dlqErrors[0][1];
      }
      //else unknown err
      throw new RequeueException(`unknown error for id ${id}: ${errs.map((a) => a[1].reason).join(", ")}`);
    }
    this.logger.debug(`successful parse for id ${id}`);

    //get all the results
    const dataResults = results.flatMap((a) => (a[1] as PromiseFulfilledResult<SchemaRows<Column[]>[]>).value);
    return dataResults;
  }

  //returns false on failure
  async writeData(blockTime: Date, dataResults: SchemaRows<Column[]>[], id: string): Promise<void> {
    //check if any results
    if (dataResults.length === 0 || dataResults.every((a) => a.rows.length === 0)) {
      this.logger.debug(`no data for id ${id}`);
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
    this.logger.log(`writing data for id ${id} at blockTime ${blockTime.toISOString()}`);

    try {
      await this.dataWriter.writeData(blockTime, schemaDataMap);
    } catch (e) {
      this.logger.error(`error writing data for id ${id}: ${e}`);
      throw new RequeueException(`error writing data for id ${id}: ${e}`);
    }
  }
}
