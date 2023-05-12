import type { Schema } from "./db";
import type { Parser, ProcessedDataPoint } from "./parser";

export interface IDataWriter<DataPoints extends Record<string, unknown>> {
  name: string;
  init(schema: Schema<DataPoints>): void;
  write(data: ProcessedDataPoint<DataPoints>[]): void;
}

export interface IHandler<DataPoints extends Record<string, unknown>> {
  name: string;
  init(...args: unknown[]): void;
  getParsers(): Parser<DataPoints>[];
}
