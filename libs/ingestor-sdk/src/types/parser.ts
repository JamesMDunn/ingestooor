import type { BaseCache } from "./cache";
import type { Column, SchemaRows } from "./data";
import { ConsoleLogger, type ILogger } from "./log";
import type { IAccountMessage, IInstructionMessage, ISlotStatisticsMessage, ITransactionMessage } from "./messages";
import type { Utility } from "./utility";

export type Filter = {
  program: string;
};

export interface IParser {
  name: string;
  filters: Filter[];

  init(cache: BaseCache, logger: ILogger, utility: Utility): Promise<void>;
}

//a simple abstract base that implements the IParser interface
//and handles storing what is passed in init method
export abstract class BaseParser implements IParser {
  constructor(public name: string, public filters: Filter[]) {}

  cache?: BaseCache = undefined;
  logger: ILogger = new ConsoleLogger();
  utility?: Utility = undefined;

  async init(cache: BaseCache, logger: ILogger, utility: Utility): Promise<void> {
    this.cache = cache;
    this.logger = logger;
    this.utility = utility;
    await this.startup();
  }

  //any startup logic for parser
  //could override this
  startup(): Promise<void> {
    return Promise.resolve();
  }
}

export interface ITransactionParser extends IParser {
  processTransaction(transaction: ITransactionMessage): Promise<SchemaRows<Column[]>[]> | SchemaRows<Column[]>[];
}

export interface ISlotStatisticsParser extends IParser {
  processSlotStatistics(slotStatistics: ISlotStatisticsMessage): Promise<SchemaRows<Column[]>[]>;
}

export interface IInstructionParser extends IParser {
  processInstruction(ix: IInstructionMessage): Promise<SchemaRows<Column[]>[]>;
}

export interface IAccountParser extends IParser {
  processAccount(account: IAccountMessage): Promise<SchemaRows<Column[]>[]>;
}
