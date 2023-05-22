import type { ICache } from "./cache";
import type { Column, QueryRowFromColumns, Schema } from "./data";
import type { ILogger } from "./log";
import type { IAccountMessage, IInstructionMessage, ITransactionMessage } from "./messages";

export type Filter = {
  program: string;
};

export interface IParser {
  group: string;
  name: string;
  filters: Filter[];

  init(cache: ICache, logger: ILogger): Promise<void>;
}

//a simple abstract base that implements the IParser interface
//and handles storing what is passed in init method
export abstract class BaseParser implements IParser {
  constructor(public group: string, public name: string, public filters: Filter[]) {}

  cache?: ICache = undefined;
  logger: ILogger = console;

  init(cache: ICache, logger: ILogger): Promise<void> {
    this.cache = cache;
    this.logger = logger;
    return Promise.resolve();
  }
}

export interface IParserT<C extends Column[]> extends IParser {
  schema: Schema<C>;
}

export interface ITransactionParser<C extends Column[]> extends IParserT<C> {
  processTransaction(transaction: ITransactionMessage): Promise<QueryRowFromColumns<C>[]>;
}

export interface IInstructionParser<C extends Column[]> extends IParserT<C> {
  processInstruction(ix: IInstructionMessage): Promise<QueryRowFromColumns<C>[]>;
}

export interface IAccountParser<C extends Column[]> extends IParserT<C> {
  processAccount(account: IAccountMessage): Promise<QueryRowFromColumns<C>[]>;
}
