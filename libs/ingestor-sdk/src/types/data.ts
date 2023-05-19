type AsTSPrimitive<T extends string> = T extends "text"
  ? string
  : T extends "number" | "smallint" | "bigint"
  ? number
  : T extends "boolean"
  ? boolean
  : T extends `${infer U}[]`
  ? AsTSPrimitive<U>[]
  : T extends "bytea"
  ? Buffer
  : T extends "date"
  ? Date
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
};

export interface ICache {
  get(key: string): Promise<string | null>;
  set(key: string, value: string): Promise<void>;
  getMany(keys: string[]): Promise<string[]>;
  setMany(keyValues: { key: string; value: string }[]): Promise<void>;
  //generic versions
  get<T>(key: string): Promise<T | null>;
  set<T>(key: string, value: T): Promise<void>;
  getMany<T>(keys: string[]): Promise<T[]>;
  setMany<T>(keyValues: { key: string; value: T }[]): Promise<void>;
  //atomic setters in the future if needed
}