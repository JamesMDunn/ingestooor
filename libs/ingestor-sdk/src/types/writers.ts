import type { Column, QueryRowFromColumns, Schema } from "./db";
import type { Parser } from "./parser";

export interface IDataWriter<Col extends Column[]> {
  name: string;
  init(schema: Schema<Col>): void;
  write(data: QueryRowFromColumns<Col>[]): void;
}

export interface IHandler<Col extends Column[]> {
  name: string;
  init(...args: unknown[]): void;
  getParsers(): Parser<Col>[];
}
