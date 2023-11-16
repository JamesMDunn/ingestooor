type AsTSPrimitive<T extends string> = T extends "text" | "pubkey"
  ? string
  : T extends "smallint" | "number" | "decimal" | "integer"
  ? number
  : T extends "bigint"
  ? string | number
  : T extends "boolean"
  ? boolean
  : T extends "bytea"
  ? Buffer
  : T extends "date"
  ? Date
  : T extends "timestamp"
  ? Date | number
  : T extends `${infer U}[]`
  ? AsTSPrimitive<U>[]
  : never;

type IsRequired<T, Required extends boolean> = Required extends false ? T | undefined : T;

export type Column = {
  name: string;
  type: string;
  required: boolean;
};

export type QueryRowFromColumns<T extends Column[]> = {
  [K in keyof T]: IsRequired<AsTSPrimitive<T[K]["type"]>, T[K]["required"]>;
};

export type Schema<T extends Column[]> = {
  tableName: string;
  columns: T;
  insertProcName?: string;
};

export type SchemaRows<T extends Column[]> = {
  schema: Schema<T>;
  rows: QueryRowFromColumns<T>[];
};
