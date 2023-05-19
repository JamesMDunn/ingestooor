import type { Column, QueryRowFromColumns, Schema } from "./data";

export interface IDataWriter<Col extends Column[]> {
  name: string;
  init(schema: Schema<Col>): void;
  write(data: QueryRowFromColumns<Col>[]): void;
}

