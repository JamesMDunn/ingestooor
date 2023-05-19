import type { AccountInfo, ParsedInstruction, ParsedTransaction, PublicKey } from "@solana/web3.js";
import type { Column, QueryRowFromColumns, Schema, ICache } from "./data";

export type Filter = {
  program: PublicKey;
};

export interface IParser {
  name: string;
  filters: Filter[];
}

export interface IParserT<C extends Column[]> extends IParser {
  schema: Schema<C>;

  init(cache: ICache): Promise<void>;
}

export interface ITransactionParser<C extends Column[]> extends IParserT<C> {
  processTransaction(transaction: ParsedTransaction): Promise<QueryRowFromColumns<C>[]>;
}

export interface IInstructionParser<C extends Column[]> extends IParserT<C> {
  processInstruction(ix: ParsedInstruction): Promise<QueryRowFromColumns<C>[]>;
}

export interface IAccountParser<C extends Column[]> extends IParserT<C> {
  processAccount<T>(account: AccountInfo<T>): Promise<QueryRowFromColumns<C>[]>;
}

//a generic constructor
type Ctor<T> = { new(): T };
//a bucket of parser constructors
const implementations: Ctor<IParser>[] = [];
//a decorator for implementers to register their parser
export function Parser(group: string, name: string) {
  console.log(`registering parser ${group}/${name}`);
  return function <T extends Ctor<IParser>>(ctor: T) {
    console.log(`registered parser ${group}/${name}`);
    implementations.push(ctor);
    return ctor;
  };
}
//the method for the engine to get all the parsers
export function getParserImplementations(): Ctor<IParser>[] {
  return implementations;
}